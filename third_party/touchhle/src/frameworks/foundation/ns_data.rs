/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `NSData` and `NSMutableData`.

use super::ns_string::to_rust_string;
use super::{NSInteger, NSRange, NSUInteger};
use crate::frameworks::foundation::ns_keyed_unarchiver::decode_current_data;
use crate::fs::{FsError, GuestOpenOptions, GuestPath};
use crate::mem::{ConstPtr, ConstVoidPtr, MutPtr, MutVoidPtr, Ptr};
use crate::objc::{
    autorelease, id, msg, nil, objc_classes, release, retain, ClassExports, HostObject, NSZonePtr,
};
use crate::{msg_class, Environment};
use std::io::Read;

pub(super) struct NSDataHostObject {
    pub(super) bytes: MutVoidPtr,
    pub(super) length: NSUInteger,
    free_when_done: bool,
}
impl HostObject for NSDataHostObject {}

fn set_error(env: &mut Environment, error: MutPtr<id>, code: NSInteger) {
    if !error.is_null() {
        let domain = super::ns_string::get_static_str(env, super::ns_error::NSCocoaErrorDomain);
        let failure: id = msg_class![env; NSError errorWithDomain:domain code:code userInfo:nil];
        env.mem.write(error, failure);
    }
}

fn read_failure(env: &mut Environment, this: id, error: MutPtr<id>, code: NSInteger) -> id {
    set_error(env, error, code);
    release(env, this);
    nil
}

pub const CLASSES: ClassExports = objc_classes! {

(env, this, _cmd);

// NSData doesn't seem to be an abstract class?
@implementation NSData: NSObject

+ (id)allocWithZone:(NSZonePtr)_zone {
    let host_object = Box::new(NSDataHostObject {
        bytes: Ptr::null(),
        length: 0,
        free_when_done: true,
    });
    env.objc.alloc_object(this, host_object, &mut env.mem)
}

+ (id)data {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new init];
    autorelease(env, new)
}

+ (id)dataWithBytesNoCopy:(MutVoidPtr)bytes
                   length:(NSUInteger)length {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithBytesNoCopy:bytes length:length];
    autorelease(env, new)
}

+ (id)dataWithBytesNoCopy:(MutVoidPtr)bytes
                   length:(NSUInteger)length
             freeWhenDone:(bool)free_when_done {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithBytesNoCopy:bytes length:length freeWhenDone:free_when_done];
    autorelease(env, new)
}

+ (id)dataWithBytes:(ConstVoidPtr)bytes
             length:(NSUInteger)length {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithBytes:bytes length:length];
    autorelease(env, new)
}

+ (id)dataWithContentsOfFile:(id)path {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithContentsOfFile:path];
    autorelease(env, new)
}

+ (id)dataWithContentsOfMappedFile:(id)path {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithContentsOfMappedFile:path];
    autorelease(env, new)
}

+ (id)dataWithContentsOfURL:(id)url {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithContentsOfURL:url];
    autorelease(env, new)
}
+ (id)dataWithContentsOfURL:(id)url options:(NSUInteger)options error:(MutPtr<id>)error {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithContentsOfURL:url options:options error:error];
    autorelease(env, new)
}
+ (id)dataWithContentsOfFile:(id)path options:(NSUInteger)options error:(MutPtr<id>)error {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithContentsOfFile:path options:options error:error];
    autorelease(env, new)
}

+ (id)dataWithData:(id)data {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithData:data];
    autorelease(env, new)
}

// Calling the standard `init` is also allowed, in which case we just get data
// of size 0.

- (id)initWithBytesNoCopy:(MutVoidPtr)bytes
                   length:(NSUInteger)length {
    msg![env; this initWithBytesNoCopy:bytes length:length freeWhenDone:true]
}

- (id)initWithBytesNoCopy:(MutVoidPtr)bytes
                   length:(NSUInteger)length
             freeWhenDone:(bool)free_when_done {
    let host_object = env.objc.borrow_mut::<NSDataHostObject>(this);
    assert!(host_object.bytes.is_null() && host_object.length == 0);
    host_object.bytes = bytes;
    host_object.length = length;
    host_object.free_when_done = free_when_done;
    this
}

- (id)initWithBytes:(ConstVoidPtr)bytes
              length:(NSUInteger)length {
    let host_object = env.objc.borrow_mut::<NSDataHostObject>(this);
    assert!(host_object.bytes.is_null() && host_object.length == 0);
    let alloc = env.mem.alloc(length);
    env.mem.memmove(alloc, bytes, length);
    host_object.bytes = alloc;
    host_object.length = length;
    this
}

- (id)initWithData:(id)data {
    let bytes: ConstVoidPtr = msg![env; data bytes];
    let length: NSUInteger = msg![env; data length];
    msg![env; this initWithBytes:bytes length:length]
}

- (id)initWithContentsOfURL:(id)url { // NSURL *
    msg![env; this initWithContentsOfURL:url options:0u32 error:(MutPtr::<id>::null())]
}
- (id)initWithContentsOfURL:(id)url options:(NSUInteger)options error:(MutPtr<id>)error {
    if msg![env; url isFileURL] {
        let ns_path: id = msg![env; url path];
        msg![env; this initWithContentsOfFile:ns_path options:options error:error]
    } else {
        // Network-backed NSData loading is not implemented. Report the Cocoa
        // unsupported-scheme error instead of asserting or claiming success.
        read_failure(env, this, error, 262)
    }
}

- (id)initWithContentsOfFile:(id)path {
    msg![env; this initWithContentsOfFile:path options:0u32 error:(MutPtr::<id>::null())]
}
- (id)initWithContentsOfFile:(id)path options:(NSUInteger)_options error:(MutPtr<id>)error {
    // Mapped-if-safe and uncached are read strategy hints. The guest-owned
    // service supplies a private buffer; it never exposes host-file mappings.
    if path == nil {
        return read_failure(env, this, error, 258);
    }
    let path = to_rust_string(env, path).into_owned();
    log_dbg!("[(NSData*){:?} initWithContentsOfFile:{:?}]", this, path);
    let mut open_options = GuestOpenOptions::new();
    open_options.read();
    let result = env.fs.open_with_options(GuestPath::new(&path), open_options)
        .and_then(|mut file| {
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).map_err(FsError::IoError)?;
            Ok(bytes)
        });
    let bytes = match result {
        Ok(bytes) => bytes,
        Err(failure) => {
            let code = match failure {
                FsError::DoesNotExist | FsError::NonexistentParentDir => 260,
                FsError::AccessDenied => 257,
                FsError::InvalidParentDir | FsError::IsDirectory => 258,
                FsError::IoError(error) => match error.kind() {
                    std::io::ErrorKind::NotFound => 260,
                    std::io::ErrorKind::PermissionDenied => 257,
                    std::io::ErrorKind::InvalidInput => 258,
                    _ => 256,
                },
                _ => 256,
            };
            return read_failure(env, this, error, code);
        }
    };
    let size = bytes.len().try_into().unwrap();
    let alloc = env.mem.alloc(size);
    let slice = env.mem.bytes_at_mut(alloc.cast(), size);
    slice.copy_from_slice(&bytes);

    let host_object = env.objc.borrow_mut::<NSDataHostObject>(this);
    host_object.bytes = alloc;
    host_object.length = size;
    this
}

- (id)initWithContentsOfMappedFile:(id)path {
    log_dbg!("[NSData initWithContentsOfMappedFile:] not using memory mapping");
    msg![env; this initWithContentsOfFile:path]
}

- (bool)writeToURL:(id)url atomically:(bool)atomic {
    msg![env; this writeToURL:url options:(atomic as u32) error:(MutPtr::<id>::null())]
}
- (bool)writeToURL:(id)url options:(NSUInteger)options error:(MutPtr<id>)error {
    if url == nil || !msg![env; url isFileURL] {
        set_error(env, error, 518); // NSFileWriteUnsupportedSchemeError
        return false;
    }
    let path: id = msg![env; url path];
    msg![env; this writeToFile:path options:options error:error]
}
- (bool)writeToFile:(id)path atomically:(bool)atomic {
    msg![env; this writeToFile:path options:(atomic as u32) error:(MutPtr::<id>::null())]
}
- (bool)writeToFile:(id)path options:(NSUInteger)options error:(MutPtr<id>)error {
    if path == nil {
        set_error(env, error, 514);
        return false;
    }
    let name = to_rust_string(env, path).into_owned();
    if name.is_empty() || name.ends_with('/') || name.contains('\0') {
        set_error(env, error, 514);
        return false;
    }
    let file = GuestPath::new(&name);
    let object = env.objc.borrow::<NSDataHostObject>(this);
    let bytes = if object.length == 0 {
        &[][..]
    } else {
        env.mem.bytes_at(object.bytes.cast(), object.length)
    };
    let result = match options {
        0 => env.fs.write(file, bytes),
        1 => env.fs.write_atomically(file, bytes),
        2 => env.fs.write_new(file, bytes),
        // Do not silently drop exclusive creation or data-protection flags.
        _ => { set_error(env, error, 512); return false; }
    };
    if let Err(reason) = result {
        let code = match reason {
            FsError::AccessDenied => 513,
            FsError::AlreadyExist => 516,
            FsError::ReadonlyParentDir => 642,
            FsError::IsDirectory | FsError::InvalidParentDir => 514,
            FsError::DoesNotExist | FsError::NonexistentParentDir => 4,
            _ => 512,
        };
        set_error(env, error, code);
        return false;
    }
    true
}

- (())dealloc {
    let &NSDataHostObject { bytes, free_when_done, .. } = env.objc.borrow(this);
    if !bytes.is_null() && free_when_done {
        env.mem.free(bytes);
    }
    env.objc.dealloc_object(this, &mut env.mem)
}

// NSCopying implementation
- (id)copyWithZone:(NSZonePtr)_zone {
    retain(env, this)
}

// NSCoding implementation
- (id)initWithCoder:(id)coder {
    release(env, this);
    // Note: Assuming NSKeyedUnarchiver as coder here
    decode_current_data(env, coder, /* is_mutable: */ true)
}

- (id)mutableCopyWithZone:(NSZonePtr)_zone {
    let bytes: ConstVoidPtr = msg![env; this bytes];
    let length: NSUInteger = msg![env; this length];
    let new = msg_class![env; NSMutableData alloc];
    msg![env; new initWithBytes:(bytes.cast_mut()) length:length]
}

- (ConstVoidPtr)bytes {
    env.objc.borrow::<NSDataHostObject>(this).bytes.cast_const()
}
- (NSUInteger)length {
    env.objc.borrow::<NSDataHostObject>(this).length
}

- (bool)isEqualToData:(id)other {
    // FIXME: Avoid allocation
    let a = to_rust_slice(env, this).to_owned();
    let b = to_rust_slice(env, other);
    a == b
}

- (())getBytes:(MutPtr<u8>)buffer length:(NSUInteger)length {
    let length = length.min(env.objc.borrow::<NSDataHostObject>(this).length);
    let range = NSRange { location: 0, length };
    msg![env; this getBytes:buffer range:range]
}

- (())getBytes:(MutPtr<u8>)buffer range:(NSRange)range {
    if range.length == 0 {
        return;
    }
    let &NSDataHostObject { bytes, length, .. } = env.objc.borrow(this);
    // TODO: throw NSRangeException if out-of-range instead of panic?
    assert!(range.location < length && range.location + range.length <= length);
    env.mem.memmove(
        buffer.cast(),
        bytes.cast_const() + range.location,
        range.length,
    );
}

- (())getBytes:(MutPtr<u8>)buffer {
    let &NSDataHostObject { bytes, length, .. } = env.objc.borrow(this);
    env.mem.memmove(
        buffer.cast(),
        bytes.cast_const(),
        length,
    );
}

@end

@implementation NSMutableData: NSData

+ (id)data {
    msg![env; this dataWithCapacity:0u32]
}

+ (id)dataWithCapacity:(NSUInteger)capacity {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithCapacity:capacity];
    autorelease(env, new)
}

+ (id)dataWithLength:(NSUInteger)length {
    let new: id = msg![env; this alloc];
    let new: id = msg![env; new initWithLength:length];
    autorelease(env, new)
}

- (id)initWithCapacity:(NSUInteger)_capacity {
    msg![env; this init]
}

- (id)initWithLength:(NSUInteger)length {
    let host_object = env.objc.borrow_mut::<NSDataHostObject>(this);
    assert!(host_object.bytes.is_null() && host_object.length == 0);
    let alloc = env.mem.calloc(length);
    host_object.bytes = alloc;
    host_object.length = length;
    this
}

- (id)copyWithZone:(NSZonePtr)_zone {
    let bytes: ConstVoidPtr = msg![env; this bytes];
    let length: NSUInteger = msg![env; this length];
    let new = msg_class![env; NSData alloc];
    msg![env; new initWithBytes:bytes length:length]
}

- (())increaseLengthBy:(NSUInteger)add_len {
    let &NSDataHostObject { bytes, length, .. } = env.objc.borrow(this);
    let new_len = length + add_len;
    let new_bytes = env.mem.realloc(bytes, new_len);
    let host = env.objc.borrow_mut::<NSDataHostObject>(this);
    host.length = new_len;
    host.bytes = new_bytes;
    log_dbg!("increaseLengthBy bytes {:?}, new_bytes {:?}; length {}, new_len {}", bytes, new_bytes, length, new_len);
}

- (())appendData:(id)other_data { // NSData *
    let other_bytes: ConstVoidPtr = msg![env; other_data bytes];
    let other_bytes: ConstPtr<u8> = other_bytes.cast();
    let other_length: NSUInteger = msg![env; other_data length];
    log_dbg!("appendData other_data {:?}, other_bytes {:?}, other_length {}", other_data, other_bytes, other_length);
    msg![env; this appendBytes:other_bytes length:other_length]
}

- (())appendBytes:(ConstPtr<u8>)append_bytes length:(NSUInteger)append_length {
    let old_len = env.objc.borrow::<NSDataHostObject>(this).length;
    let old_bytes = env.objc.borrow::<NSDataHostObject>(this).bytes;
    () = msg![env; this increaseLengthBy:append_length];
    let &NSDataHostObject { bytes, length, .. } = env.objc.borrow(this);
    log_dbg!("appendBytes old_len {}, append_length {}, length {}", old_len, append_length, length);
    log_dbg!("appendBytes old_bytes {:?}, append_bytes {:?}, bytes {:?}", old_bytes, append_bytes, bytes);
    env.mem.memmove(bytes + old_len, append_bytes.cast(), append_length);
}

- (MutVoidPtr)mutableBytes {
    let host_obj = env.objc.borrow_mut::<NSDataHostObject>(this);
    assert!(host_obj.length != 0);
    host_obj.bytes
}

- (())setLength:(NSUInteger)new_length {
    let &NSDataHostObject {bytes, length, .. } = env.objc.borrow(this);
    let new_bytes = env.mem.realloc(bytes, new_length);
    if new_length > length {
        env.mem.bytes_at_mut(new_bytes.cast(), new_length)[length as usize..].fill(0);
    }
    let host = env.objc.borrow_mut::<NSDataHostObject>(this);
    host.length = new_length;
    host.bytes = new_bytes;
    log_dbg!("setLength bytes {:?}, new_bytes {:?}; length {}, new_len {}", bytes, new_bytes, length, new_length);
}

@end

};

pub fn to_rust_slice(env: &mut Environment, data: id) -> &[u8] {
    let borrowed_data = env.objc.borrow::<NSDataHostObject>(data);
    if borrowed_data.length == 0 {
        return &[];
    }
    assert!(!borrowed_data.bytes.is_null());
    env.mem
        .bytes_at(borrowed_data.bytes.cast(), borrowed_data.length)
}
