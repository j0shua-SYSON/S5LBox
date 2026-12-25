/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! UIKit NIB Archives decoder. This is _not_ a part of public API!
//!
//! Resources:
//! - [UIKit NIB Archives](https://www.mothersruin.com/software/Archaeology/reverse/uinib.html)
//! - [NibArchive File Format](https://github.com/matsmattsson/nibsqueeze/blob/master/NibArchive.md)

use crate::environment::Environment;
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string::{from_rust_string, get_static_str, to_rust_string};
use crate::frameworks::foundation::{NSInteger, NSUInteger};
use crate::mem::ConstVoidPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, retain, ClassExports, HostObject,
    NSZonePtr,
};
use nibarchive::{NIBArchive, Value, ValueVariant};

struct NIBArchiveDecoderHostObject {
    archive: NIBArchive,
    current_object_idx: Option<u32>,
    /// linear map of idx => id
    already_unarchived: Vec<Option<id>>,
    delegate: id,
}
impl HostObject for NIBArchiveDecoderHostObject {}

// A NIB can store a numeric value more compactly than the type requested
// by the view. In particular a float-valued progress or font key can be
// encoded as an integer or a double.
fn number(value: &ValueVariant) -> f64 {
    match value {
        ValueVariant::Int8(i) => f64::from(*i),
        ValueVariant::Int16(i) => f64::from(*i),
        ValueVariant::Int32(i) => f64::from(*i),
        ValueVariant::Int64(i) => *i as f64,
        ValueVariant::Bool(b) => f64::from(u8::from(*b)),
        ValueVariant::Float(f) => f64::from(*f),
        ValueVariant::Double(d) => *d,
        _ => 0.0,
    }
}

fn decode_number(env: &mut Environment, coder: id, key: id) -> f64 {
    get_value_to_decode_for_key(env, coder, key).map_or(0.0, |val| number(val.value()))
}

fn geometry<const N: usize>(env: &mut Environment, coder: id, key: id) -> [f32; N] {
    let Some(ValueVariant::Data(data)) =
        get_value_to_decode_for_key(env, coder, key).map(Value::value)
    else {
        return [0.0; N];
    };
    match data.first() {
        Some(6) if data.len() == 1 + 4 * N => std::array::from_fn(|i| {
            f32::from_le_bytes(data[1 + 4 * i..5 + 4 * i].try_into().unwrap())
        }),
        Some(7) if data.len() == 1 + 8 * N => std::array::from_fn(|i| {
            f64::from_le_bytes(data[1 + 8 * i..9 + 8 * i].try_into().unwrap()) as f32
        }),
        _ => [0.0; N],
    }
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

@implementation _touchHLE_NIBArchiveDecoder: NSCoder

+ (id)allocWithZone:(NSZonePtr)_zone { // struct _NSZone*
    let unarchiver = Box::new(NIBArchiveDecoderHostObject {
        archive: NIBArchive::new_unchecked(
            Default::default(), Default::default(), Default::default(), Default::default()
        ),
        current_object_idx: None,
        already_unarchived: Vec::new(),
        delegate: nil,
    });
    env.objc.alloc_object(this, unarchiver, &mut env.mem)
}

- (id)_touchHLE_initForReadingWithData:(id)data {
    if data == nil {
        return nil;
    }

    let length: NSUInteger = msg![env; data length];
    let bytes: ConstVoidPtr = msg![env; data bytes];

    let archive: NIBArchive = NIBArchive::from_bytes(env.mem.bytes_at(bytes.cast(), length)).unwrap();

    // for (i, object) in archive.objects().iter().enumerate() {
    //     let class_name = object.class_name(archive.class_names()).name();
    //     println!("[{i}] Object of a class '{class_name}':");
    //
    //     let values: &[nibarchive::Value] = object.values(archive.values());
    //     for (j, value) in values.iter().enumerate() {
    //         let key = value.key(archive.keys());
    //         let inner_value = value.value();
    //         println!("-- [{j}] {key}: {inner_value:?}");
    //     }
    // }

    let host_obj = env.objc.borrow_mut::<NIBArchiveDecoderHostObject>(this);
    assert!(host_obj.already_unarchived.is_empty());
    assert!(host_obj.current_object_idx.is_none());

    let objects_count = archive.objects().len();

    host_obj.already_unarchived = vec![None; objects_count];
    host_obj.archive = archive;

    // we start from the 'top'
    host_obj.current_object_idx = Some(0);

    this
}

- (())dealloc {
    let host_obj: &mut NIBArchiveDecoderHostObject = env.objc.borrow_mut(this);
    let already_unarchived = std::mem::take(&mut host_obj.already_unarchived);

    for &object in already_unarchived.iter().flatten() {
        release(env, object);
    }

    env.objc.dealloc_object(this, &mut env.mem)
}

// TODO: implement calls to delegate methods
// weak/non-retaining
- (())setDelegate:(id)delegate { // id<?>
    let host_object = env.objc.borrow_mut::<NIBArchiveDecoderHostObject>(this);
    host_object.delegate = delegate;
}
- (id)delegate {
    env.objc.borrow::<NIBArchiveDecoderHostObject>(this).delegate
}

// These methods drive most of the decoding. They get called in two cases:
// - By the code that initiates the unarchival, e.g. UINib, to retrieve
//   top-level objects.
// - By the object currently being unarchived, i.e. something that had
//   `initWithCoder:` called on it, to retrieve objects from its scope.
// They are all from the NSCoder abstract class and they return default values
// if the key is unknown.

- (bool)decodeBoolForKey:(id)key {
    decode_number(env, this, key) != 0.0
}
- (f32)decodeFloatForKey:(id)key {
    decode_number(env, this, key) as f32
}
- (f64)decodeDoubleForKey:(id)key {
    decode_number(env, this, key)
}
- (NSInteger)decodeIntegerForKey:(id)key {
    decode_number(env, this, key) as NSInteger
}
- (i32)decodeInt32ForKey:(id)key {
    decode_number(env, this, key) as i32
}
- (i64)decodeInt64ForKey:(id)key {
    match get_value_to_decode_for_key(env, this, key).map(Value::value) {
        Some(ValueVariant::Int64(n)) => *n,
        Some(value) => number(value) as i64,
        None => 0,
    }
}
- (i32)decodeIntForKey:(id)key { // NSString *
    msg![env; this decodeIntegerForKey:key]
}


- (id)decodeObjectForKey:(id)key { // NSString*
    let Some(val) = get_value_to_decode_for_key(env, this, key) else {
        return nil;
    };
    let &ValueVariant::ObjectRef(idx) = val.value() else {
        return nil;
    };

    let object = unarchive_obj(env, this, idx);

    // on behalf of the caller
    retain(env, object);
    autorelease(env, object)
}

- (bool)containsValueForKey:(id)key { // NSString*
    assert!(key != nil);
    get_value_to_decode_for_key(env, this, key).is_some()
}

// These come from a category in UIKit's UIGeometry.h
- (CGPoint)decodeCGPointForKey:(id)key {
    let [x, y] = geometry(env, this, key);
    CGPoint { x, y }
}
- (CGSize)decodeCGSizeForKey:(id)key {
    let [width, height] = geometry(env, this, key);
    CGSize { width, height }
}
- (CGRect)decodeCGRectForKey:(id)key {
    let [x, y, width, height] = geometry(env, this, key);
    CGRect {
        origin: CGPoint { x, y },
        size: CGSize { width, height },
    }
}

@end

};

fn borrow_host_obj(env: &mut Environment, unarchiver: id) -> &mut NIBArchiveDecoderHostObject {
    env.objc.borrow_mut(unarchiver)
}

fn get_value_to_decode_for_key(env: &mut Environment, unarchiver: id, key: id) -> Option<&Value> {
    let key = to_rust_string(env, key); // TODO: avoid copying string
    let host_obj = borrow_host_obj(env, unarchiver);
    let current_idx = host_obj.current_object_idx.unwrap();

    let obj = host_obj
        .archive
        .objects()
        .get(current_idx as usize)
        .unwrap();
    obj.values(host_obj.archive.values())
        .iter()
        .find(|&val| val.key(host_obj.archive.keys()) == &key)
        .map(|v| v as _)
}

fn unarchive_obj(env: &mut Environment, unarchiver: id, idx: u32) -> id {
    let host_obj = borrow_host_obj(env, unarchiver);
    if let Some(existing) = host_obj.already_unarchived[idx as usize] {
        return existing;
    }

    let object = host_obj.archive.objects().get(idx as usize).unwrap();
    let class_name = object.class_name(host_obj.archive.class_names()).name();

    log_dbg!(
        "Unarchiving object of a class '{}' at index {}",
        class_name,
        idx
    );

    let class = {
        // get_known_class needs &mut ObjC, so we can't call it
        // while holding a reference to the class name, since it
        // is ultimately owned by ObjC via the host object
        let class_name = class_name.to_string();
        env.objc.get_known_class(&class_name, &mut env.mem)
    };

    let host_obj = borrow_host_obj(env, unarchiver); // reborrow
    let old_current_idx = host_obj.current_object_idx;
    host_obj.current_object_idx = Some(idx);

    let new_object: id = msg![env; class alloc];
    let new_object: id = msg![env; new_object initWithCoder:unarchiver];

    let host_obj = borrow_host_obj(env, unarchiver); // reborrow
    host_obj.current_object_idx = old_current_idx;

    let host_obj = borrow_host_obj(env, unarchiver); // reborrow
    host_obj.already_unarchived[idx as usize] = Some(new_object);
    new_object
}

pub fn decode_current_array(env: &mut Environment, unarchiver: id) -> Vec<id> {
    let host_obj = borrow_host_obj(env, unarchiver);
    let current_idx = host_obj.current_object_idx.unwrap();

    let mut indicies = vec![];

    let object = host_obj
        .archive
        .objects()
        .get(current_idx as usize)
        .unwrap();
    let values: &[Value] = object.values(host_obj.archive.values());
    for (i, value) in values.iter().enumerate() {
        let key = value.key(host_obj.archive.keys());
        let inner_value = value.value();
        if i == 0 {
            assert_eq!("NSInlinedValue", key);
            let &ValueVariant::Bool(b) = inner_value else {
                unreachable!()
            };
            assert!(b); //  Can this ever be false?
            continue;
        }
        assert_eq!("UINibEncoderEmptyKey", key);

        let &ValueVariant::ObjectRef(next_idx) = inner_value else {
            unreachable!()
        };
        indicies.push(next_idx);
    }

    let mut array: Vec<id> = vec![];
    for next_idx in indicies {
        let host_obj = borrow_host_obj(env, unarchiver); // reborrow
        let old_current_idx = host_obj.current_object_idx;
        host_obj.current_object_idx = Some(next_idx);

        let next_obj = unarchive_obj(env, unarchiver, next_idx);
        retain(env, next_obj);
        array.push(next_obj);

        let host_obj = borrow_host_obj(env, unarchiver); // reborrow
        host_obj.current_object_idx = old_current_idx;
    }
    array
}

pub fn decode_current_dict(env: &mut Environment, unarchiver: id) -> Vec<(id, id)> {
    // Trick: dict is an array of key-value-key-value sequence
    let array = decode_current_array(env, unarchiver);
    // Note: we need to release as `dict_from_keys_and_objects`
    // would retain them later
    for &obj in &array {
        release(env, obj);
    }
    array
        .as_chunks::<2>()
        .0
        .iter()
        .map(|chunks| (chunks[0], chunks[1]))
        .collect()
}

pub fn decode_current_string(env: &mut Environment, unarchiver: id) -> id {
    let host_obj = borrow_host_obj(env, unarchiver);
    let current_idx = host_obj.current_object_idx.unwrap();

    let object = host_obj
        .archive
        .objects()
        .get(current_idx as usize)
        .unwrap();
    let values: &[Value] = object.values(host_obj.archive.values());
    assert_eq!(1, values.len());

    let value = &values[0];
    let key = value.key(host_obj.archive.keys());
    assert_eq!("NS.bytes", key);

    let inner_value = value.value();
    let ValueVariant::Data(inner_data) = inner_value else {
        unreachable!()
    };

    let str = String::from_utf8(inner_data.clone()).unwrap();
    log_dbg!("decode_current_string {str}");
    from_rust_string(env, str)
}

pub fn decode_current_number(env: &mut Environment, unarchiver: id) -> id {
    let host_obj = borrow_host_obj(env, unarchiver);
    let current_idx = host_obj.current_object_idx.unwrap();

    let object = host_obj
        .archive
        .objects()
        .get(current_idx as usize)
        .unwrap();
    let values: &[Value] = object.values(host_obj.archive.values());
    assert_eq!(1, values.len());

    let value = &values[0];
    let key = value.key(host_obj.archive.keys());

    match key.as_str() {
        "NS.intval" => {
            let ns_key: id = get_static_str(env, "NS.intval");
            let int: NSInteger = msg![env; unarchiver decodeIntegerForKey:ns_key];
            release(env, ns_key);
            let num = msg_class![env; NSNumber alloc];
            msg![env; num initWithInteger:int]
        }
        _ => unimplemented!("decode_current_number: {key}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn handles_compact_and_double_ui_values() {
        assert_eq!(number(&ValueVariant::Double(0.625)) as f32, 0.625);
        assert_eq!(number(&ValueVariant::Float(-1.25)), -1.25);
        assert_eq!(number(&ValueVariant::Int8(7)), 7.0);
        assert_eq!(number(&ValueVariant::Bool(true)), 1.0);
        assert_eq!(number(&ValueVariant::Nil), 0.0);
    }
}
