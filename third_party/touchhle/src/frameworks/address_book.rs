/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! An empty, isolated address book for apps running in the guest.
//! Never request access to the host's Contacts database.

use crate::dyld::{export_c_func, FunctionExports};
use crate::frameworks::foundation::ns_array;
use crate::mem::ConstVoidPtr;
use crate::objc::{id, msg_class, nil};
use crate::Environment;

pub const DYLIB: crate::dyld::HostDylib = crate::dyld::HostDylib {
    path: "/System/Library/Frameworks/AddressBook.framework/AddressBook",
    aliases: &[],
    class_exports: &[],
    constant_exports: &[],
    function_exports: &[FUNCTIONS],
};

fn ABAddressBookCreate(env: &mut Environment) -> id {
    msg_class![env; NSObject new]
}

fn ABAddressBookGetPersonCount(_: &mut Environment, _: id) -> i32 { 0 }
fn ABAddressBookGetGroupCount(_: &mut Environment, _: id) -> i32 { 0 }

fn ABAddressBookCopyArrayOfAllPeople(env: &mut Environment, book: id) -> id {
    if book == nil { nil } else { ns_array::from_vec(env, vec![]) }
}
fn ABAddressBookCopyArrayOfAllGroups(env: &mut Environment, book: id) -> id {
    ABAddressBookCopyArrayOfAllPeople(env, book)
}
fn ABAddressBookCopyArrayOfAllPeopleInSource(env: &mut Environment, book: id, _: id) -> id {
    ABAddressBookCopyArrayOfAllPeople(env, book)
}
fn ABAddressBookCopyPeopleWithName(env: &mut Environment, book: id, _: id) -> id {
    ABAddressBookCopyArrayOfAllPeople(env, book)
}
fn ABAddressBookGetPersonWithRecordID(_: &mut Environment, _: id, _: i32) -> id { nil }
fn ABAddressBookGetGroupWithRecordID(_: &mut Environment, _: id, _: i32) -> id { nil }
fn ABAddressBookHasUnsavedChanges(_: &mut Environment, _: id) -> bool { false }
fn ABAddressBookRevert(_: &mut Environment, _: id) {}

// This book has no external writers and cannot generate an external change.
fn ABAddressBookRegisterExternalChangeCallback(
    _: &mut Environment, _: id, _: ConstVoidPtr, _: ConstVoidPtr,
) {}
fn ABAddressBookUnregisterExternalChangeCallback(
    _: &mut Environment, _: id, _: ConstVoidPtr, _: ConstVoidPtr,
) {}

fn ABPersonGetSortOrdering(_: &mut Environment) -> u32 { 0 }
fn ABPersonGetCompositeNameFormat(_: &mut Environment) -> u32 { 0 }

const FUNCTIONS: FunctionExports = &[
    export_c_func!(ABAddressBookCreate()),
    export_c_func!(ABAddressBookGetPersonCount(_)),
    export_c_func!(ABAddressBookGetGroupCount(_)),
    export_c_func!(ABAddressBookCopyArrayOfAllPeople(_)),
    export_c_func!(ABAddressBookCopyArrayOfAllGroups(_)),
    export_c_func!(ABAddressBookCopyArrayOfAllPeopleInSource(_, _)),
    export_c_func!(ABAddressBookCopyPeopleWithName(_, _)),
    export_c_func!(ABAddressBookGetPersonWithRecordID(_, _)),
    export_c_func!(ABAddressBookGetGroupWithRecordID(_, _)),
    export_c_func!(ABAddressBookHasUnsavedChanges(_)),
    export_c_func!(ABAddressBookRevert(_)),
    export_c_func!(ABAddressBookRegisterExternalChangeCallback(_, _, _)),
    export_c_func!(ABAddressBookUnregisterExternalChangeCallback(_, _, _)),
    export_c_func!(ABPersonGetSortOrdering()),
    export_c_func!(ABPersonGetCompositeNameFormat()),
];
