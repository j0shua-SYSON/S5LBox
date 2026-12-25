//! `UIGeometry.h`
//!
//! See also [crate::frameworks::core_graphics::cg_geometry].

use crate::abi::{impl_GuestRet_for_large_struct, GuestArg};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::core_graphics::{CGPoint, CGRect, CGSize};
use crate::frameworks::foundation::ns_string;
use crate::mem::SafeRead;
use crate::objc::{autorelease, id};
use crate::Environment;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
#[repr(C, packed)]
pub struct UIEdgeInsets {
    pub top: f32,
    pub left: f32,
    pub bottom: f32,
    pub right: f32,
}
unsafe impl SafeRead for UIEdgeInsets {}
impl_GuestRet_for_large_struct!(UIEdgeInsets);
impl GuestArg for UIEdgeInsets {
    const REG_COUNT: usize = 4;
    fn from_regs(r: &[u32]) -> Self {
        Self {
            top: f32::from_bits(r[0]),
            left: f32::from_bits(r[1]),
            bottom: f32::from_bits(r[2]),
            right: f32::from_bits(r[3]),
        }
    }
    fn to_regs(self, r: &mut [u32]) {
        r[..4].copy_from_slice(&[
            self.top.to_bits(),
            self.left.to_bits(),
            self.bottom.to_bits(),
            self.right.to_bits(),
        ]);
    }
}
impl UIEdgeInsets {
    pub fn inset(self, mut rect: CGRect) -> CGRect {
        rect.origin.x += self.left;
        rect.origin.y += self.top;
        rect.size.width -= self.left + self.right;
        rect.size.height -= self.top + self.bottom;
        rect
    }
}

pub const CONSTANTS: ConstantExports = &[(
    "_UIEdgeInsetsZero",
    HostConstant::Custom(|env| {
        env.mem
            .alloc_and_write(UIEdgeInsets::default())
            .cast()
            .cast_const()
    }),
)];

fn NSStringFromUIEdgeInsets(env: &mut Environment, value: UIEdgeInsets) -> id {
    let UIEdgeInsets {
        top,
        left,
        bottom,
        right,
    } = value;
    let string = ns_string::from_rust_string(env, format!("{{{top}, {left}, {bottom}, {right}}}"));
    autorelease(env, string)
}

fn UIEdgeInsetsFromString(env: &mut Environment, value: id) -> UIEdgeInsets {
    let text = ns_string::to_rust_string(env, value);
    let Some(inner) = text
        .trim()
        .strip_prefix('{')
        .and_then(|s| s.strip_suffix('}'))
    else {
        return UIEdgeInsets::default();
    };
    let mut values = inner.split(',').map(|s| s.trim().parse::<f32>().ok());
    match (
        values.next(),
        values.next(),
        values.next(),
        values.next(),
        values.next(),
    ) {
        (Some(Some(top)), Some(Some(left)), Some(Some(bottom)), Some(Some(right)), None) => {
            UIEdgeInsets {
                top,
                left,
                bottom,
                right,
            }
        }
        _ => UIEdgeInsets::default(),
    }
}

// Apple's documentation says all of these return zeroes if the input is not
// well-formed.
pub fn CGPointFromString(env: &mut Environment, string: id) -> CGPoint {
    if string.is_null() { return Default::default(); }
    ns_string::to_rust_string(env, string)
        .parse()
        .unwrap_or_default()
}
pub fn CGSizeFromString(env: &mut Environment, string: id) -> CGSize {
    if string.is_null() { return Default::default(); }
    ns_string::to_rust_string(env, string)
        .parse()
        .unwrap_or_default()
}
pub fn CGRectFromString(env: &mut Environment, string: id) -> CGRect {
    if string.is_null() { return Default::default(); }
    ns_string::to_rust_string(env, string)
        .parse()
        .unwrap_or_default()
}

pub fn NSStringFromCGPoint(env: &mut Environment, point: CGPoint) -> id {
    let s = ns_string::from_rust_string(env, point.to_string());
    autorelease(env, s)
}
pub fn NSStringFromCGSize(env: &mut Environment, size: CGSize) -> id {
    let s = ns_string::from_rust_string(env, size.to_string());
    autorelease(env, s)
}
pub fn NSStringFromCGRect(env: &mut Environment, rect: CGRect) -> id {
    let s = ns_string::from_rust_string(env, rect.to_string());
    autorelease(env, s)
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(UIEdgeInsetsFromString(_)),
    export_c_func!(NSStringFromUIEdgeInsets(_)),
    export_c_func!(CGPointFromString(_)),
    export_c_func!(CGSizeFromString(_)),
    export_c_func!(CGRectFromString(_)),
    export_c_func!(NSStringFromCGPoint(_)),
    export_c_func!(NSStringFromCGSize(_)),
    export_c_func!(NSStringFromCGRect(_)),
];
