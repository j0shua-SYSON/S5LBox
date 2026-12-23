/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSPropertyListSerialization`.

use super::{ns_array, ns_data, ns_dictionary, ns_string, NSUInteger};
use super::{
    ns_array::ArrayHostObject, ns_data::NSDataHostObject, ns_dictionary::DictionaryHostObject,
    ns_value::NSNumberHostObject,
};
use crate::frameworks::core_foundation::time::apple_epoch;
use crate::frameworks::foundation::ns_date::NSDateHostObject;
use crate::fs::GuestPath;
use crate::mem::{MutPtr, MutVoidPtr};
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, Class, ClassExports,
};
use crate::Environment;
use plist::Value;
use std::io::Cursor;
use std::time::{Duration, SystemTime};

pub type NSPropertyListMutabilityOptions = NSUInteger;
pub const NSPropertyListImmutable: NSPropertyListMutabilityOptions = 0;
pub const NSPropertyListMutableContainers: NSPropertyListMutabilityOptions = 1;
pub const NSPropertyListMutableContainersAndLeaves: NSPropertyListMutabilityOptions = 2;

pub type NSPropertyListFormat = NSUInteger;
pub const NSPropertyListXMLFormat_v1_0: NSPropertyListFormat = 100;
pub const NSPropertyListBinaryFormat_v1_0: NSPropertyListFormat = 200;

// The legacy methods return an owned error string on failure.
pub(crate) fn fail(env: &mut Environment, error: MutPtr<id>, reason: &str) -> id {
    if !error.is_null() {
        let text = ns_string::from_rust_string(env, reason.into());
        env.mem.write(error, text);
    }
    nil
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation NSPropertyListSerialization: NSObject

+ (id)dataFromPropertyList:(id)plist
                    format:(NSPropertyListFormat)format
          errorDescription:(MutPtr<id>)error_string {
    if !error_string.is_null() { env.mem.write(error_string, nil); }
    let Some(value) = property_list(env, plist) else {
        return fail(env, error_string, "Invalid property list");
    };
    let mut buf = Vec::new();
    let result = match format {
        NSPropertyListBinaryFormat_v1_0 => value.to_writer_binary(&mut buf),
        NSPropertyListXMLFormat_v1_0 => value.to_writer_xml(&mut buf),
        _ => return fail(env, error_string, "Unsupported property list format"),
    };
    if result.is_err() { return fail(env, error_string, "Could not encode property list"); }
    let Ok(len) = u32::try_from(buf.len()) else {
        return fail(env, error_string, "Property list too large");
    };
    let Some(ptr) = env.mem.try_alloc_in_heap(None, len) else {
        return fail(env, error_string, "Insufficient memory for property list");
    };
    env.mem.bytes_at_mut(ptr.cast(), len).copy_from_slice(&buf);
    msg_class![env; NSData dataWithBytesNoCopy:ptr length:len]
}

+ (id)propertyListFromData:(id)data
          mutabilityOption:(NSPropertyListMutabilityOptions)opt
                    format:(MutPtr<NSPropertyListFormat>)format
          errorDescription:(MutPtr<id>)error_string {
    if !error_string.is_null() { env.mem.write(error_string, nil); }
    if data == nil || opt > NSPropertyListMutableContainersAndLeaves {
        return fail(env, error_string, "Invalid property list arguments");
    }
    let parsed = parse(ns_data::to_rust_slice(env, data));
    let property_list = finish(env, parsed, opt, format, error_string);
    autorelease(env, property_list)
}

@end

};

type Parsed = Result<(Value, NSPropertyListFormat), &'static str>;
fn parse(slice: &[u8]) -> Parsed {
    let root =
        Value::from_reader(Cursor::new(slice)).map_err(|_| "Failed to parse property list")?;
    if !valid_value(&root, 0) {
        return Err("Unsupported property list value");
    }
    let format = if slice.starts_with(b"bplist") {
        NSPropertyListBinaryFormat_v1_0
    } else {
        NSPropertyListXMLFormat_v1_0
    };
    Ok((root, format))
}

// The create API owns its result. Foundation autoreleases the same value.
fn finish(
    env: &mut Environment,
    parsed: Parsed,
    opt: NSPropertyListMutabilityOptions,
    format: MutPtr<NSPropertyListFormat>,
    error: MutPtr<id>,
) -> id {
    if opt > NSPropertyListMutableContainersAndLeaves {
        return fail(env, error, "Invalid property list arguments");
    }
    let (value, kind) = match parsed {
        Ok(value) => value,
        Err(reason) => return fail(env, error, reason),
    };
    if !format.is_null() {
        env.mem.write(format, kind);
    }
    deserialize_plist(env, &value, opt)
}

pub(crate) fn from_stream_bytes(
    env: &mut Environment,
    bytes: &[u8],
    opt: NSPropertyListMutabilityOptions,
    format: MutPtr<NSPropertyListFormat>,
    error: MutPtr<id>,
) -> id {
    finish(env, parse(bytes), opt, format, error)
}

fn valid_value(value: &Value, depth: usize) -> bool {
    if depth > 128 {
        return false;
    }
    match value {
        Value::Array(a) => a.iter().all(|v| valid_value(v, depth + 1)),
        Value::Dictionary(d) => d.values().all(|v| valid_value(v, depth + 1)),
        Value::Uid(_) => false,
        _ => true,
    }
}

/// Internals of `initWithContentsOfFile:` on `NSArray` and `NSDictionary`.
/// Returns `nil` on failure.
pub(super) fn deserialize_plist_from_file(
    env: &mut Environment,
    path: &GuestPath,
    array_expected: bool,
) -> id {
    log_dbg!("Reading plist from {:?}.", path);
    let Ok(bytes) = env.fs.read(path) else {
        log_dbg!("Couldn't read file, returning nil.");
        return nil;
    };

    let root = match Value::from_reader(Cursor::new(bytes)) {
        Ok(root) => root,
        Err(err) => {
            log_dbg!("Couldn't parse plist, returning nil: {}", err);
            return nil;
        }
    };

    if !valid_value(&root, 0) {
        return nil;
    }
    if array_expected && root.as_array().is_none() {
        log_dbg!("Plist root is not array, returning nil.");
        return nil;
    }
    if !array_expected && root.as_dictionary().is_none() {
        log_dbg!("Plist root is not dictionary, returning nil.");
        return nil;
    }

    // Note: The top-most container mutability may change
    // depending on the caller.
    // (see `NSMutableArray` and `NSMutableDictionary` implementations)
    deserialize_plist(env, &root, NSPropertyListImmutable)
}

fn deserialize_plist(
    env: &mut Environment,
    value: &Value,
    mut_options: NSPropertyListMutabilityOptions,
) -> id {
    match value {
        Value::Array(array) => {
            let array = array
                .iter()
                .map(|value| deserialize_plist(env, value, mut_options))
                .collect();
            match mut_options {
                NSPropertyListImmutable => ns_array::from_vec(env, array),
                NSPropertyListMutableContainers | NSPropertyListMutableContainersAndLeaves => {
                    ns_array::mutable_from_vec(env, array)
                }
                _ => unreachable!(),
            }
        }
        Value::Dictionary(dict) => {
            let pairs: Vec<_> = dict
                .iter()
                .map(|(key, value)| {
                    (
                        ns_string::from_rust_string(env, key.clone()),
                        deserialize_plist(env, value, mut_options),
                    )
                })
                .collect();
            // Unlike ns_array::from_vec and ns_string::from_rust_string,
            // this will retain the keys and values!
            let ns_dict = match mut_options {
                NSPropertyListImmutable => ns_dictionary::dict_from_keys_and_objects(env, &pairs),
                NSPropertyListMutableContainers | NSPropertyListMutableContainersAndLeaves => {
                    ns_dictionary::mutable_dict_from_keys_and_objects(env, &pairs)
                }
                _ => unreachable!(),
            };
            // ...so they need to be released.
            for (key, value) in pairs {
                release(env, key);
                release(env, value);
            }
            ns_dict
        }
        Value::Boolean(b) => {
            let number: id = msg_class![env; NSNumber alloc];
            let b: bool = *b;
            msg![env; number initWithBool:b]
        }
        Value::Data(d) => {
            let length: NSUInteger = d.len().try_into().unwrap();
            let alloc: MutVoidPtr = env.mem.alloc(length);
            env.mem
                .bytes_at_mut(alloc.cast(), length)
                .copy_from_slice(d);
            let ns_data = match mut_options {
                NSPropertyListImmutable | NSPropertyListMutableContainers => {
                    msg_class![env; NSData alloc]
                }
                NSPropertyListMutableContainersAndLeaves => msg_class![env; NSMutableData alloc],
                _ => unreachable!(),
            };
            msg![env; ns_data initWithBytesNoCopy:alloc length:length]
        }
        Value::Date(date_val) => {
            let time: SystemTime = (*date_val).into();
            let time_interval = time
                .duration_since(apple_epoch())
                .map(|delta| delta.as_secs_f64())
                .unwrap_or_else(|error| -error.duration().as_secs_f64());
            let date: id = msg_class![env; NSDate alloc];
            msg![env; date initWithTimeIntervalSinceReferenceDate:time_interval]
        }
        Value::Integer(int) => {
            let number: id = msg_class![env; NSNumber alloc];
            // TODO: is this the correct order of preference? does it matter?
            if let Some(int64) = int.as_signed() {
                let longlong: i64 = int64;
                msg![env; number initWithLongLong:longlong]
            } else if let Some(uint64) = int.as_unsigned() {
                let ulonglong: u64 = uint64;
                msg![env; number initWithUnsignedLongLong:ulonglong]
            } else {
                unreachable!(); // according to plist crate docs
            }
        }
        Value::Real(real) => {
            let number: id = msg_class![env; NSNumber alloc];
            let double: f64 = *real;
            msg![env; number initWithDouble:double]
        }
        Value::String(s) => match mut_options {
            NSPropertyListImmutable | NSPropertyListMutableContainers => {
                ns_string::from_rust_string(env, s.clone())
            }
            NSPropertyListMutableContainersAndLeaves => {
                ns_string::mutable_from_rust_string(env, s.clone())
            }
            _ => unreachable!(),
        },
        Value::Uid(_) => {
            // These are probably only used by NSKeyedUnarchiver, which does not
            // currently use this code in our implementation.
            unimplemented!("deserialize plist value: {:?}", value);
        }
        _ => {
            unreachable!() // enum is marked inexhaustive, but shouldn't be
        }
    }
}

pub(super) fn property_list(env: &mut Environment, plist: id) -> Option<Value> {
    serialize_plist(env, plist, &mut Vec::new())
}

fn serialize_plist(env: &mut Environment, plist: id, parents: &mut Vec<id>) -> Option<Value> {
    // Reject cycles, but allow a shared child in separate parts of the tree.
    if plist == nil || parents.len() > 128 || parents.contains(&plist) {
        return None;
    }
    let class: Class = msg![env; plist class];
    let dict_class = env.objc.get_known_class("NSDictionary", &mut env.mem);
    let arr_class = env.objc.get_known_class("NSArray", &mut env.mem);
    let str_class = env.objc.get_known_class("NSString", &mut env.mem);
    let data_class = env.objc.get_known_class("NSData", &mut env.mem);

    Some(if env.objc.class_is_subclass_of(class, dict_class) {
        if !env.objc.get_class_name(class).starts_with("_touchHLE_NS") {
            return None;
        }
        let pairs: Vec<_> = env
            .objc
            .borrow::<DictionaryHostObject>(plist)
            .map
            .values()
            .flatten()
            .copied()
            .collect();
        let mut dict = plist::dictionary::Dictionary::new();
        parents.push(plist);
        for (key, val) in pairs {
            let key_class: Class = msg![env; key class];
            if !env.objc.class_is_subclass_of(key_class, str_class) {
                return None;
            }
            let key = ns_string::to_rust_string(env, key).into_owned();
            dict.insert(key, serialize_plist(env, val, parents)?);
        }
        parents.pop();
        Value::Dictionary(dict)
    } else if env.objc.class_is_subclass_of(class, arr_class) {
        if !env.objc.get_class_name(class).starts_with("_touchHLE_NS") {
            return None;
        }
        let items = env.objc.borrow::<ArrayHostObject>(plist).array.clone();
        parents.push(plist);
        let array = items
            .into_iter()
            .map(|value| serialize_plist(env, value, parents))
            .collect::<Option<Vec<_>>>()?;
        parents.pop();
        Value::Array(array)
    } else if env.objc.class_is_subclass_of(class, str_class) {
        Value::String(ns_string::to_rust_string(env, plist).into_owned())
    } else if class == env.objc.get_known_class("NSNumber", &mut env.mem) {
        match env.objc.borrow::<NSNumberHostObject>(plist) {
            NSNumberHostObject::Bool(b) => Value::Boolean(*b),
            NSNumberHostObject::Int(i) => Value::from(*i),
            NSNumberHostObject::UnsignedInt(ui) => Value::from(*ui),
            NSNumberHostObject::Float(f) => Value::from(*f),
            NSNumberHostObject::Double(d) => Value::from(*d),
            NSNumberHostObject::LongLong(ll) => Value::from(*ll),
            NSNumberHostObject::UnsignedLongLong(ull) => Value::from(*ull),
            NSNumberHostObject::Short(s) => Value::from(*s),
            NSNumberHostObject::UnsignedShort(us) => Value::from(*us),
            NSNumberHostObject::Char(c) => Value::from(*c),
        }
    } else if env.objc.class_is_subclass_of(class, data_class) {
        let data = env.objc.borrow::<NSDataHostObject>(plist);
        Value::Data(env.mem.bytes_at(data.bytes.cast(), data.length).to_vec())
    } else if class == env.objc.get_known_class("NSDate", &mut env.mem) {
        let interval = env.objc.borrow::<NSDateHostObject>(plist).time_interval;
        let offset = Duration::try_from_secs_f64(interval.abs()).ok()?;
        let time = if interval < 0.0 {
            apple_epoch().checked_sub(offset)?
        } else {
            apple_epoch().checked_add(offset)?
        };
        Value::Date(time.into())
    } else {
        return None;
    })
}
