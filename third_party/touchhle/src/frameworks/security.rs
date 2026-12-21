/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Security.framework linkage for apps which probe for a keychain at startup.
//! Guest items have no backing store. Never forward calls to the host keychain.

use super::core_foundation::CFTypeRef;
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant, HostDylib};
use crate::mem::MutPtr;
use crate::objc::nil;
use crate::Environment;

pub const DYLIB: HostDylib = HostDylib {
    path: "/System/Library/Frameworks/Security.framework/Security",
    aliases: &[],
    class_exports: &[],
    constant_exports: &[CONSTANTS],
    function_exports: &[FUNCTIONS],
};

const CONSTANTS: ConstantExports = &[
    ("_kSecClass", HostConstant::NSString("class")),
    ("_kSecClassGenericPassword", HostConstant::NSString("genp")),
    ("_kSecClassInternetPassword", HostConstant::NSString("inet")),
    ("_kSecAttrAccount", HostConstant::NSString("acct")),
    ("_kSecAttrAccessGroup", HostConstant::NSString("agrp")),
    ("_kSecAttrService", HostConstant::NSString("svce")),
    ("_kSecAttrLabel", HostConstant::NSString("labl")),
    ("_kSecAttrGeneric", HostConstant::NSString("gena")),
    ("_kSecValueData", HostConstant::NSString("v_Data")),
    ("_kSecReturnData", HostConstant::NSString("r_Data")),
    ("_kSecReturnAttributes", HostConstant::NSString("r_Attributes")),
    ("_kSecMatchLimit", HostConstant::NSString("m_Limit")),
    ("_kSecMatchLimitOne", HostConstant::NSString("m_LimitOne")),
    ("_kSecMatchLimitAll", HostConstant::NSString("m_LimitAll")),
];

const ERR_SEC_NOT_AVAILABLE: i32 = -25291;

fn unavailable(env: &mut Environment, result: MutPtr<CFTypeRef>) -> i32 {
    if !result.is_null() {
        env.mem.write(result, nil);
    }
    ERR_SEC_NOT_AVAILABLE
}

fn SecItemCopyMatching(env: &mut Environment, _query: CFTypeRef, result: MutPtr<CFTypeRef>) -> i32 {
    unavailable(env, result)
}

fn SecItemAdd(env: &mut Environment, _attributes: CFTypeRef, result: MutPtr<CFTypeRef>) -> i32 {
    unavailable(env, result)
}

fn SecItemUpdate(_env: &mut Environment, _query: CFTypeRef, _attributes: CFTypeRef) -> i32 {
    ERR_SEC_NOT_AVAILABLE
}

fn SecItemDelete(_env: &mut Environment, _query: CFTypeRef) -> i32 {
    ERR_SEC_NOT_AVAILABLE
}

const FUNCTIONS: FunctionExports = &[
    export_c_func!(SecItemCopyMatching(_, _)),
    export_c_func!(SecItemAdd(_, _)),
    export_c_func!(SecItemUpdate(_, _)),
    export_c_func!(SecItemDelete(_)),
];
