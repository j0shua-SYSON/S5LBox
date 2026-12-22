/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `stdio.h`

use super::posix_io::{
    self, off_t, O_APPEND, O_CREAT, O_EXCL, O_RDONLY, O_RDWR, O_TRUNC, O_WRONLY, STDERR_FILENO,
    STDIN_FILENO, STDOUT_FILENO,
};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::fs::GuestPath;
use crate::libc::errno::{get_errno, set_errno, EBUSY, EEXIST, EINVAL};
use crate::libc::string::strlen;
use crate::mem::{ConstPtr, ConstVoidPtr, GuestUSize, Mem, MutPtr, MutVoidPtr, Ptr, SafeRead};
use crate::Environment;

use crate::environment::{ThreadBlock, ThreadId};
use crate::libc::mach::time::mach_absolute_time;
use std::collections::HashMap;
use std::io::Write;

// Standard C functions

pub mod printf;

const EOF: i32 = -1;

#[derive(Default)]
struct FILEHostObject {
    /// `ungetc()` implementation
    pushbacks: Vec<u8>,
    lock_count: u32,
    owning_thread: Option<ThreadId>,
}

#[allow(clippy::upper_case_acronyms)]
/// C `FILE` struct. This is an opaque type in C, so the definition here is our
/// own.
pub(crate) struct FILE {
    fd: posix_io::FileDescriptor,
}
unsafe impl SafeRead for FILE {}

#[derive(Default)]
pub struct State {
    file_streams: HashMap<MutPtr<FILE>, FILEHostObject>,
    redirected_stdout: Option<MutPtr<FILE>>,
}
impl State {
    fn get_mut(env: &mut Environment) -> &mut Self {
        &mut env.libc_state.stdio
    }
    fn get_file_host_obj_mut(
        &mut self,
        mem: &mut Mem,
        file_ptr: MutPtr<FILE>,
    ) -> &mut FILEHostObject {
        let FILE { fd } = mem.read(file_ptr);
        if matches!(fd, STDIN_FILENO | STDOUT_FILENO | STDERR_FILENO)
            && !self.file_streams.contains_key(&file_ptr)
        {
            // Special case, need to do a lazy creation of host object
            self.file_streams
                .insert(file_ptr, FILEHostObject::default());
        }
        self.file_streams.get_mut(&file_ptr).unwrap()
    }
    pub(crate) fn try_acquire_file_object_lock(
        &mut self,
        mem: &mut Mem,
        file_ptr: MutPtr<FILE>,
        thread_id: ThreadId,
    ) -> bool {
        let FILEHostObject {
            lock_count,
            owning_thread,
            ..
        } = self.get_file_host_obj_mut(mem, file_ptr);
        if *lock_count == 0 {
            assert!(owning_thread.is_none());
            *lock_count = 1;
            *owning_thread = Some(thread_id);
            true
        } else {
            false
        }
    }
}

fn _touchHLE_check_file_object_lock(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    let FILEHostObject {
        lock_count,
        owning_thread,
        ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    // Technically, stdio should use same locking mechanism as `flockfile`.
    // Practically, we don't need that as we are single host threaded.
    //
    // Still, an app can call a stdio function with currently
    // `flockfile`-locked FILE object from another thread.
    // TODO: handle indirect locking
    assert!(
        (owning_thread.is_none() && *lock_count == 0) || *owning_thread == Some(env.current_thread)
    );
}

#[allow(non_camel_case_types)]
type fpos_t = off_t;

fn open_stream(env: &mut Environment, filename: ConstPtr<u8>, mode: ConstPtr<u8>) -> i32 {
    // Some testing on macOS suggests Apple's implementation will just ignore
    // flags it doesn't know about, and unfortunately real-world apps seem to
    // rely on this, e.g. using "wt" to mean open for writing in text mode,
    // even though that's not a real flag. The one thing that is required is for
    // a known basic mode (r/w/a) to come first.

    if filename.is_null() || mode.is_null() {
        set_errno(env, EINVAL);
        return -1;
    }
    let mode = env.mem.cstr_at(mode);
    let [basic_mode @ (b'r' | b'w' | b'a'), flags @ ..] = mode else {
        set_errno(env, EINVAL);
        return -1;
    };
    let mut plus = false;
    for &flag in flags {
        match flag {
            // binary flag does nothing on UNIX
            b'b' => (),
            b'+' => plus = true,
            other => {
                log!("Tolerating unrecognized fopen() mode flag: {:?}", other);
            }
        }
    }

    let flags = match (basic_mode, plus) {
        (b'r', false) => O_RDONLY,
        (b'r', true) => O_RDWR,
        (b'w', false) => O_WRONLY | O_CREAT | O_TRUNC,
        (b'w', true) => O_RDWR | O_CREAT | O_TRUNC,
        (b'a', false) => O_WRONLY | O_APPEND | O_CREAT,
        (b'a', true) => O_RDWR | O_APPEND | O_CREAT,
        _ => unreachable!(),
    };

    posix_io::open_direct(env, filename, flags)
}

fn fopen(env: &mut Environment, filename: ConstPtr<u8>, mode: ConstPtr<u8>) -> MutPtr<FILE> {
    match open_stream(env, filename, mode) {
        -1 => Ptr::null(),
        fd => {
            let res = env.mem.alloc_and_write(FILE { fd });
            assert!(!State::get_mut(env).file_streams.contains_key(&res));
            State::get_mut(env)
                .file_streams
                .insert(res, FILEHostObject::default());
            res
        }
    }
}

fn freopen(
    env: &mut Environment,
    filename: ConstPtr<u8>,
    mode: ConstPtr<u8>,
    stream: MutPtr<FILE>,
) -> MutPtr<FILE> {
    if stream.is_null() {
        set_errno(env, EINVAL);
        return Ptr::null();
    }
    _touchHLE_check_file_object_lock(env, stream);
    let previous = env.mem.read(stream).fd;
    // Keep the FILE pointer (including the one in __stdoutp) stable. Only
    // redirect inside the guest file service, never the host's descriptors.
    posix_io::close(env, previous);
    let fd = open_stream(env, filename, mode);
    env.mem.write(stream, FILE { fd });
    let state = State::get_mut(env);
    state
        .file_streams
        .get_mut(&stream)
        .unwrap()
        .pushbacks
        .clear();
    if previous == STDOUT_FILENO {
        state.redirected_stdout = Some(stream);
    }
    if fd == -1 {
        Ptr::null()
    } else {
        stream
    }
}

fn fread(
    env: &mut Environment,
    mut buffer: MutVoidPtr,
    item_size: GuestUSize,
    n_items: GuestUSize,
    file_ptr: MutPtr<FILE>,
) -> GuestUSize {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);

    if item_size == 0 {
        return 0;
    }

    // Yes, the item_size/n_items split doesn't mean anything. The C standard
    // really does expect you to just multiply and divide like this, with no
    // attempt being made to ensure a whole number are read or written!
    let Some(mut total_size) = item_size.checked_mul(n_items) else {
        set_errno(env, EINVAL);
        return 0;
    };
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    let already_read = if !pushbacks.is_empty() {
        let to_copy = pushbacks.len().min(total_size as usize);
        let offset = pushbacks.len() - to_copy;

        pushbacks[offset..].reverse();
        let to_copy: GuestUSize = to_copy.try_into().unwrap();
        env.mem
            .bytes_at_mut(buffer.cast(), to_copy)
            .copy_from_slice(&pushbacks[offset..]);
        pushbacks.truncate(offset);

        // ungetc moved this descriptor back. Move it forward for the bytes
        // provided by the pushback stack, as fgetc does for a single byte.
        if to_copy != 0 {
            let FILE { fd } = env.mem.read(file_ptr);
            if posix_io::lseek(env, fd, to_copy.into(), SEEK_CUR) < 0 {
                return to_copy / item_size;
            }
        }
        if total_size == to_copy {
            return total_size / item_size;
        }
        total_size -= to_copy;
        let ptr: MutPtr<u8> = buffer.cast();
        buffer = (ptr + to_copy).cast();
        to_copy
    } else {
        0
    };
    let FILE { fd } = env.mem.read(file_ptr);
    let mut read = already_read;
    while total_size != 0 {
        crate::host::poll_control();
        let count = posix_io::read(env, fd, buffer, total_size);
        if count <= 0 {
            break;
        } // EOF or error; retain completed items.
        let count: GuestUSize = count.try_into().unwrap();
        read += count;
        total_size -= count;
        buffer = (buffer.cast::<u8>() + count).cast();
    }
    // TODO: ferror() support.
    read / item_size
}

fn fgetc(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    if let Some(pushback) = pushbacks.pop() {
        let new_offset = posix_io::lseek(env, fd, 1, SEEK_CUR);
        assert!(new_offset > 0); // TODO: handle error
        return pushback.into();
    }

    let buffer = env.mem.alloc(1);
    let result = if posix_io::read(env, fd, buffer, 1) == 1 {
        i32::from(env.mem.read(buffer.cast::<u8>()))
    } else {
        EOF
    };
    env.mem.free(buffer);
    result
}

fn getc(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // `getc` is essentially identical to the `fgetc`
    fgetc(env, file_ptr)
}

/// `Handle getc() when the buffer ran out`
/// Ref <https://github.com/openbsd/src/blob/3b5bd91ebfd321ca2ed72ebf0b0debf1f4192118/lib/libc/stdio/rget.c#L43>
fn __srget(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // OpenBSD implementation refills the internal buffer, but we don't
    getc(env, file_ptr)
}

fn ungetc(env: &mut Environment, c: i32, file_ptr: MutPtr<FILE>) -> i32 {
    if c == EOF {
        return EOF;
    }
    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    if posix_io::lseek(env, fd, 0, SEEK_CUR) <= 0
        || posix_io::lseek(env, fd, -1, SEEK_CUR) < 0
    {
        return EOF;
    }
    let FILEHostObject {
        ref mut pushbacks, ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    pushbacks.push(c as u8);
    i32::from(c as u8)
}

fn fgets(
    env: &mut Environment,
    str: MutPtr<u8>,
    size: i32,
    stream: MutPtr<FILE>,
) -> MutPtr<u8> {
    if size <= 0 || str.is_null() {
        return Ptr::null();
    }
    let mut read = 0;
    while read < size as u32 - 1 {
        let byte = fgetc(env, stream);
        if byte == EOF {
            if read == 0 {
                return Ptr::null();
            }
            break;
        }
        env.mem.write(str + read, byte as u8);
        read += 1;
        if byte == i32::from(b'\n') {
            break;
        }
    }
    env.mem.write(str + read, 0);
    str
}

fn fputs(env: &mut Environment, str: ConstPtr<u8>, stream: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    let len = strlen(env, str);
    if len == 0 || fwrite(env, str.cast(), 1, len, stream) == len { 0 } else { EOF }
}

fn fputc(env: &mut Environment, c: i32, stream: MutPtr<FILE>) -> i32 {
    // C converts the int argument to unsigned char. Signed bytes and EOF
    // itself are valid input, and a successful write returns the byte.
    let byte = c as u8;
    let ptr = env.mem.alloc_and_write(byte);
    let written = fwrite(env, ptr.cast_const().cast(), 1, 1, stream);
    env.mem.free(ptr.cast());
    if written == 1 { byte.into() } else { EOF }
}

// From man page,
// `The putc() macro acts essentially identically to fputc(),
// but is a macro that expands in-line.`
fn putc(env: &mut Environment, c: i32, stream: MutPtr<FILE>) -> i32 {
    fputc(env, c, stream)
}

fn fwrite(
    env: &mut Environment,
    buffer: ConstVoidPtr,
    item_size: GuestUSize,
    n_items: GuestUSize,
    file_ptr: MutPtr<FILE>,
) -> GuestUSize {
    // TODO: handle errno properly
    set_errno(env, 0);

    if item_size == 0 || buffer.is_null() {
        return 0;
    }

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);

    let Some(total_size) = item_size.checked_mul(n_items) else {
        set_errno(env, EINVAL);
        return 0;
    };

    // TODO: Refactor, use traits instead of this hack
    match fd {
        STDOUT_FILENO => {
            let buffer_slice = env.mem.bytes_at(buffer.cast(), total_size);
            match std::io::stdout().write(buffer_slice) {
                Ok(bytes_written) => (bytes_written / (item_size as usize)) as GuestUSize,
                Err(_err) => 0,
            }
        }
        STDERR_FILENO => {
            let buffer_slice = env.mem.bytes_at(buffer.cast(), total_size);
            match std::io::stderr().write(buffer_slice) {
                Ok(bytes_written) => (bytes_written / (item_size as usize)) as GuestUSize,
                Err(_err) => 0,
            }
        }
        _ => {
            // The comment about the item_size/n_items split in fread() applies
            // here too.
            let mut written = 0;
            while written < total_size {
                crate::host::poll_control();
                let next = (buffer.cast::<u8>() + written).cast();
                let count = posix_io::write(env, fd, next, total_size - written);
                if count <= 0 {
                    break;
                }
                written += GuestUSize::try_from(count).unwrap();
            }
            // TODO: ferror() support.
            written / item_size
        }
    }
}

const SEEK_SET: i32 = posix_io::SEEK_SET;
const SEEK_CUR: i32 = posix_io::SEEK_CUR;
const SEEK_END: i32 = posix_io::SEEK_END;
fn fseek(env: &mut Environment, file_ptr: MutPtr<FILE>, offset: i32, whence: i32) -> i32 {
    fseeko(env, file_ptr, offset.into(), whence)
}
fn fseeko(env: &mut Environment, file_ptr: MutPtr<FILE>, offset: off_t, whence: i32) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);

    assert!([SEEK_SET, SEEK_CUR, SEEK_END].contains(&whence));
    match posix_io::lseek(env, fd, offset, whence) {
        -1 => -1,
        _cur_pos => {
            let FILEHostObject {
                ref mut pushbacks, ..
            } = env
                .libc_state
                .stdio
                .get_file_host_obj_mut(&mut env.mem, file_ptr);
            pushbacks.clear();
            0
        }
    }
}

fn ftell(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: What's the correct behaviour if the position is beyond 2GiB?
    ftello(env, file_ptr).try_into().unwrap()
}
fn ftello(env: &mut Environment, file_ptr: MutPtr<FILE>) -> off_t {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR)
}

fn rewind(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    // Note: this call will clean pushbacks as well
    fseek(env, file_ptr, 0, SEEK_SET);
}

fn fclose(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if file_ptr.is_null() {
        // According to the docs, this should segfault.
        // But as tested on iPhone Simulator, it doesn't
        log!("fclose(NULL) => EOF");
        return EOF;
    }

    _touchHLE_check_file_object_lock(env, file_ptr);

    // This is needed in order to force lazy instantiation
    // of stdin-like host object.
    // Why the app may need to close stdin?
    // The answer is left as an exercise for the reader.
    _ = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);

    let FILE { fd } = env.mem.read(file_ptr);
    if matches!(fd, STDIN_FILENO | STDOUT_FILENO | STDERR_FILENO) {
        log!(
            "Warning! fclose({:?}) is called for standard descriptor {}.",
            file_ptr,
            fd
        );
    }
    let state = State::get_mut(env);
    if state.redirected_stdout == Some(file_ptr) {
        state.redirected_stdout = None;
    }
    assert!(state.file_streams.remove(&file_ptr).is_some());

    env.mem.free(file_ptr.cast());

    match posix_io::close(env, fd) {
        0 => 0,
        -1 => EOF,
        _ => unreachable!(),
    }
}

fn ferror(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);

    log!("TODO: ferror() support.");
    0
}

fn fsetpos(env: &mut Environment, file_ptr: MutPtr<FILE>, pos: ConstPtr<fpos_t>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);

    let res = posix_io::lseek(env, fd, env.mem.read(pos), SEEK_SET);
    if res == -1 {
        -1
    } else {
        let FILEHostObject {
            ref mut pushbacks, ..
        } = env
            .libc_state
            .stdio
            .get_file_host_obj_mut(&mut env.mem, file_ptr);
        pushbacks.clear();
        0
    }
}

fn fgetpos(env: &mut Environment, file_ptr: MutPtr<FILE>, pos: MutPtr<fpos_t>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);

    let res = posix_io::lseek(env, fd, 0, posix_io::SEEK_CUR);
    if res == -1 {
        return -1;
    }
    env.mem.write(pos, res);
    0
}

fn feof(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::eof(env, fd)
}

fn clearerr(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::clearerr(env, fd)
}

fn fflush(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    posix_io::fflush(env, fd)
}

fn puts(env: &mut Environment, s: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if let Some(stream) = env.libc_state.stdio.redirected_stdout {
        let len = strlen(env, s);
        return if fwrite(env, s.cast(), 1, len, stream) == len && putchar(env, b'\n') != EOF {
            0
        } else {
            EOF
        };
    }
    let _ = std::io::stdout().write_all(env.mem.cstr_at(s));
    let _ = std::io::stdout().write_all(b"\n");
    // TODO: I/O error handling
    // TODO: is this the return value iPhone OS uses?
    0
}

fn putchar(env: &mut Environment, c: u8) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if let Some(stream) = env.libc_state.stdio.redirected_stdout {
        return fputc(env, c.into(), stream);
    }
    if std::io::stdout().write_all(&[c]).is_ok() {
        c.into()
    } else {
        EOF
    }
}

fn remove(env: &mut Environment, path: ConstPtr<u8>) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    if Ptr::is_null(path) {
        // TODO: set errno
        log!("remove({:?}) => -1, attempted to remove null", path);
        return -1;
    }

    match env
        .fs
        .remove(GuestPath::new(&env.mem.cstr_at_utf8(path).unwrap()))
    {
        Ok(()) => {
            log_dbg!("remove({:?}) => 0", path);
            0
        }
        Err(_) => {
            // TODO: set errno
            log!("Warning: remove({:?}) failed, returning -1", path);
            -1
        }
    }
}

fn setbuf(env: &mut Environment, file_ptr: MutPtr<FILE>, buf: ConstPtr<u8>) {
    // TODO: handle errno properly
    set_errno(env, 0);

    _touchHLE_check_file_object_lock(env, file_ptr);

    assert!(buf.is_null());
    log!(
        "Warning: ignoring a setbuf() for {:?} with NULL (unbuffered)",
        file_ptr
    );
}

fn tmpfile(env: &mut Environment) -> MutPtr<FILE> {
    // TODO: use `/tmp` instead of app specific tmp location
    let tmp_dir = env.fs.home_directory().join("tmp");
    let time = mach_absolute_time(env);
    let file = tmp_dir.join(time.to_string());
    log_dbg!("tmpfile {:?}", file);
    let tmp_filename = env.mem.alloc_and_write_cstr(file.as_str().as_bytes());
    let res = match posix_io::open_direct(env, tmp_filename.cast_const(), O_RDWR | O_CREAT | O_EXCL)
    {
        -1 => {
            assert!(get_errno(env) != EEXIST); // TODO
            Ptr::null()
        }
        fd => {
            let res = env.mem.alloc_and_write(FILE { fd });
            assert!(!State::get_mut(env).file_streams.contains_key(&res));
            State::get_mut(env).file_streams.insert(
                res,
                FILEHostObject {
                    pushbacks: Vec::new(),
                    lock_count: 0,
                    owning_thread: None,
                },
            );
            res
        }
    };
    assert!(!res.is_null());
    // Unlinking the file immediately.
    env.fs.remove(&file).unwrap();
    env.mem.free(tmp_filename.cast());
    res
}

// POSIX-specific functions

fn fileno(env: &mut Environment, file_ptr: MutPtr<FILE>) -> posix_io::FileDescriptor {
    _touchHLE_check_file_object_lock(env, file_ptr);
    let FILE { fd } = env.mem.read(file_ptr);
    fd
}

fn flockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    let FILEHostObject {
        ref mut lock_count,
        ref mut owning_thread,
        ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    match owning_thread {
        Some(thread_id) if *thread_id != env.current_thread => {
            env.yield_thread(ThreadBlock::FileObjectLock(file_ptr));
        }
        _ => {
            *lock_count = lock_count.checked_add(1).unwrap();
            *owning_thread = Some(env.current_thread);
        }
    }
}

fn ftrylockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) -> i32 {
    let FILEHostObject {
        ref mut lock_count,
        ref mut owning_thread,
        ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    match owning_thread {
        Some(thread_id) if *thread_id != env.current_thread => EBUSY,
        _ => {
            *lock_count = lock_count.checked_add(1).unwrap();
            *owning_thread = Some(env.current_thread);
            0
        }
    }
}

fn funlockfile(env: &mut Environment, file_ptr: MutPtr<FILE>) {
    let FILEHostObject {
        ref mut lock_count,
        ref mut owning_thread,
        ..
    } = env
        .libc_state
        .stdio
        .get_file_host_obj_mut(&mut env.mem, file_ptr);
    assert_eq!(*owning_thread, Some(env.current_thread));
    *lock_count = lock_count.checked_sub(1).unwrap();
    if *lock_count == 0 {
        *owning_thread = None;
    }
}

pub const CONSTANTS: ConstantExports = &[
    (
        "___stdinp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDIN_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
    (
        "___stdoutp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDOUT_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
    (
        "___stderrp",
        HostConstant::Custom(|env| -> ConstVoidPtr {
            let ptr = env.mem.alloc_and_write(FILE { fd: STDERR_FILENO });
            // Note: Host object would be created lazily
            env.mem.alloc_and_write(ptr).cast().cast_const()
        }),
    ),
];

pub const FUNCTIONS: FunctionExports = &[
    // Standard C functions
    export_c_func!(fopen(_, _)),
    export_c_func!(freopen(_, _, _)),
    export_c_func!(fread(_, _, _, _)),
    export_c_func!(fgetc(_)),
    export_c_func!(getc(_)),
    export_c_func!(__srget(_)),
    export_c_func!(ungetc(_, _)),
    export_c_func!(fgets(_, _, _)),
    export_c_func!(fputs(_, _)),
    export_c_func!(fputc(_, _)),
    export_c_func!(putc(_, _)),
    export_c_func!(fwrite(_, _, _, _)),
    export_c_func!(fseek(_, _, _)),
    export_c_func!(fseeko(_, _, _)),
    export_c_func!(ftell(_)),
    export_c_func!(ftello(_)),
    export_c_func!(rewind(_)),
    export_c_func!(fsetpos(_, _)),
    export_c_func!(fgetpos(_, _)),
    export_c_func!(feof(_)),
    export_c_func!(clearerr(_)),
    export_c_func!(fflush(_)),
    export_c_func!(fclose(_)),
    export_c_func!(ferror(_)),
    export_c_func!(puts(_)),
    export_c_func!(putchar(_)),
    export_c_func!(remove(_)),
    export_c_func!(setbuf(_, _)),
    export_c_func!(tmpfile()),
    // POSIX-specific functions
    export_c_func!(fileno(_)),
    export_c_func!(flockfile(_)),
    export_c_func!(ftrylockfile(_)),
    export_c_func!(funlockfile(_)),
];
