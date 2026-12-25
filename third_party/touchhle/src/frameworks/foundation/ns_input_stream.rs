/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Synchronous data and file streams shared by Foundation and Core Foundation.
//! Paths are resolved only by the guest filesystem when the stream is opened.
use super::{ns_data, ns_error::NSCocoaErrorDomain, ns_string, NSInteger, NSUInteger};
use crate::fs::{GuestFile, GuestOpenOptions, GuestPath};
use crate::mem::MutPtr;
use crate::objc::{
    autorelease, id, msg, msg_class, nil, objc_classes, release, ClassExports, HostObject,
    NSZonePtr,
};
use crate::Environment;
use std::io::{BufRead, BufReader, Cursor, Read};

const NOT_OPEN: u32 = 0;
const OPEN: u32 = 2;
const AT_END: u32 = 5;
const CLOSED: u32 = 6;
const ERROR: u32 = 7;

#[derive(Default)]
enum Source {
    #[default]
    None,
    File(String),
    Data(Vec<u8>),
    OfflineSocket,
}
#[derive(Default)]
struct Stream {
    source: Source,
    reader: Option<BufReader<Box<dyn Read>>>,
    status: u32,
    error_code: i32,
}
impl HostObject for Stream {}
impl Stream {
    fn fail(&mut self, code: i32) {
        self.reader = None;
        self.status = ERROR;
        self.error_code = code;
    }
    fn has_bytes(&mut self) -> bool {
        if self.status != OPEN {
            return false;
        }
        let Some(reader) = &mut self.reader else {
            return false;
        };
        match reader.fill_buf() {
            Ok([]) => self.status = AT_END,
            Ok(_) => return true,
            Err(_) => self.fail(256),
        }
        false
    }
    fn read(&mut self, bytes: &mut [u8]) -> i32 {
        if self.status == AT_END {
            return 0;
        }
        let Some(reader) = &mut self.reader else {
            return -1;
        };
        if bytes.is_empty() {
            return 0;
        }
        match reader.read(bytes) {
            Ok(0) => {
                self.status = AT_END;
                0
            }
            Ok(n) => n as i32,
            Err(_) => {
                self.fail(256);
                -1
            }
        }
    }
}

pub(crate) fn open(env: &mut Environment, stream: id) -> bool {
    if stream == nil {
        return false;
    }
    let state = env.objc.borrow_mut::<Stream>(stream);
    if state.status != NOT_OPEN {
        return false;
    }
    let reader: Box<dyn Read> = match std::mem::take(&mut state.source) {
        Source::File(path) => {
            let mut options = GuestOpenOptions::new();
            options.read();
            match env.fs.open_with_options(GuestPath::new(&path), options) {
                Ok(GuestFile::Directory | GuestFile::Socket) | Err(_) => {
                    state.fail(260);
                    return false;
                }
                Ok(file) => Box::new(file),
            }
        }
        Source::Data(bytes) => Box::new(Cursor::new(bytes)),
        Source::OfflineSocket => {
            state.fail(OFFLINE);
            return false;
        }
        Source::None => {
            state.fail(256);
            return false;
        }
    };
    state.reader = Some(BufReader::new(reader));
    state.status = OPEN;
    true
}

pub(crate) fn close(env: &mut Environment, stream: id) {
    if stream == nil {
        return;
    }
    let state = env.objc.borrow_mut::<Stream>(stream);
    state.reader = None;
    state.source = Source::None;
    state.status = CLOSED;
}

pub(crate) fn read(env: &mut Environment, stream: id, buffer: MutPtr<u8>, length: i32) -> i32 {
    if stream == nil || length < 0 || (buffer.is_null() && length != 0) {
        return -1;
    }
    if length == 0 {
        return 0;
    }
    let bytes = env.mem.bytes_at_mut(buffer.cast(), length as u32);
    env.objc.borrow_mut::<Stream>(stream).read(bytes)
}
pub(crate) fn available(env: &mut Environment, stream: id) -> bool {
    stream != nil && env.objc.borrow_mut::<Stream>(stream).has_bytes()
}
pub(crate) fn status(env: &Environment, stream: id) -> u32 {
    if stream == nil {
        ERROR
    } else {
        env.objc.borrow::<Stream>(stream).status
    }
}

pub(crate) fn read_plist(
    env: &mut Environment,
    stream: id,
    length: i32,
) -> Result<Vec<u8>, &'static str> {
    const MAX: usize = 64 * 1024 * 1024;
    if length < 0 || length as usize > MAX {
        return Err("Invalid property list length");
    }
    if stream == nil || status(env, stream) != OPEN {
        return Err("Input stream is not open");
    }
    let state = env.objc.borrow_mut::<Stream>(stream);
    let mut bytes = Vec::new();
    let limit = if length == 0 {
        MAX + 1
    } else {
        length as usize
    };
    let mut chunk = [0u8; 8192];
    while bytes.len() < limit {
        let n = chunk.len().min(limit - bytes.len());
        let read = state.read(&mut chunk[..n]);
        if read < 0 {
            return Err("Unable to read property list");
        }
        if read == 0 {
            break;
        }
        bytes.extend_from_slice(&chunk[..read as usize]);
    }
    if bytes.len() > MAX {
        return Err("Property list is too large");
    }
    if length > 0 && bytes.len() != limit {
        return Err("Incomplete property list");
    }
    Ok(bytes)
}

const OFFLINE: i32 = -1009;

/// Socket streams start unopened. The offline backend reports the error at
/// open time so callers can follow their normal failure and cleanup paths.
pub(crate) fn offline_socket(env: &mut Environment, output: bool) -> id {
    let stream: id = if output {
        msg_class![env; NSOutputStream alloc]
    } else {
        msg_class![env; NSInputStream alloc]
    };
    env.objc.borrow_mut::<Stream>(stream).source = Source::OfflineSocket;
    stream
}

pub const CLASSES: ClassExports = objc_classes! {
(env,this,_cmd);
@implementation NSStream: NSObject
+ (id)allocWithZone:(NSZonePtr)_zone {
    env.objc.alloc_object(this,Box::<Stream>::default(),&mut env.mem)
}
- (())open { open(env,this); }
- (())close { close(env,this); }
- (NSUInteger)streamStatus { status(env,this) }
- (id)streamError {
    let code=env.objc.borrow::<Stream>(this).error_code;
    if code==0 {return nil;}
    let domain=ns_string::get_static_str(env,if code==OFFLINE {
        super::ns_error::NSURLErrorDomain
    } else { NSCocoaErrorDomain });
    msg_class![env; NSError errorWithDomain:domain code:code userInfo:nil]
}
@end

@implementation NSOutputStream: NSStream
- (bool)hasSpaceAvailable { false }
- (NSInteger)write:(crate::mem::ConstPtr<u8>)_bytes maxLength:(NSUInteger)_length { -1 }
@end

@implementation NSInputStream: NSStream
+ (id)inputStreamWithFileAtPath:(id)path {
    let instance:id=msg![env; this alloc];
    let instance:id=msg![env; instance initWithFileAtPath:path];
    autorelease(env,instance)
}
+ (id)inputStreamWithURL:(id)url {
    let instance:id=msg![env; this alloc];
    let instance:id=msg![env; instance initWithURL:url];
    autorelease(env,instance)
}
+ (id)inputStreamWithData:(id)data {
    let instance:id=msg![env; this alloc];
    let instance:id=msg![env; instance initWithData:data];
    autorelease(env,instance)
}
- (id)initWithFileAtPath:(id)path {
    if path==nil {release(env,this);return nil;}
    let path=ns_string::to_rust_string(env,path).into_owned();
    env.objc.borrow_mut::<Stream>(this).source=Source::File(path);
    this
}
- (id)initWithURL:(id)url {
    if url==nil || !msg![env; url isFileURL] {release(env,this);return nil;}
    let path:id=msg![env; url path];
    msg![env; this initWithFileAtPath:path]
}
- (id)initWithData:(id)data {
    if data==nil {release(env,this);return nil;}
    let bytes=ns_data::to_rust_slice(env,data).to_vec();
    env.objc.borrow_mut::<Stream>(this).source=Source::Data(bytes);
    this
}
- (NSInteger)read:(MutPtr<u8>)buffer maxLength:(NSUInteger)length {
    read(env,this,buffer,length as i32)
}
- (bool)hasBytesAvailable { available(env,this) }
@end
};
