/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! Core Animation transformations in the 32-bit guest ABI.

use crate::abi::{impl_GuestRet_for_large_struct, GuestArg};
use crate::dyld::{export_c_func, ConstantExports, FunctionExports, HostConstant};
use crate::frameworks::core_graphics::cg_affine_transform::CGAffineTransform;
use crate::matrix::Matrix;
use crate::mem::SafeRead;
use crate::Environment;

#[repr(C, packed)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CATransform3D([[f32; 4]; 4]);

unsafe impl SafeRead for CATransform3D {}
impl GuestArg for CATransform3D {
    const REG_COUNT: usize = 16;
    fn from_regs(regs: &[u32]) -> Self {
        Self(std::array::from_fn(|i| {
            std::array::from_fn(|j| f32::from_bits(regs[4 * i + j]))
        }))
    }
    fn to_regs(self, regs: &mut [u32]) {
        let rows = self.0;
        for (reg, v) in regs.iter_mut().zip(rows.into_iter().flatten()) {
            *reg = v.to_bits();
        }
    }
}
impl_GuestRet_for_large_struct!(CATransform3D);

// A guest row is one column of the compositor's column-vector transform.
impl From<CATransform3D> for Matrix<4> {
    fn from(value: CATransform3D) -> Self {
        Matrix::from_columns(value.0)
    }
}

impl From<CGAffineTransform> for CATransform3D {
    fn from(value: CGAffineTransform) -> Self {
        let matrix: Matrix<4> = value.into();
        Self(*matrix.columns())
    }
}

impl CATransform3D {
    const IDENTITY: Self = Self([
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]);

    pub(super) fn affine(self) -> CGAffineTransform {
        let [[a, b, _, _], [c, d, _, _], _, [tx, ty, _, _]] = self.0;
        CGAffineTransform { a, b, c, d, tx, ty }
    }

    pub(super) fn is_affine(self) -> bool {
        self == Self::from(self.affine())
    }

    fn rotation(angle: f32, x: f32, y: f32, z: f32) -> Self {
        let len = x.hypot(y).hypot(z);
        if len == 0.0 {
            return Self::IDENTITY;
        }
        let (x, y, z) = (x / len, y / len, z / len);
        let (s, c) = angle.sin_cos();
        let t = 1.0 - c;
        Self([
            [t * x * x + c, t * x * y + s * z, t * x * z - s * y, 0.0],
            [t * x * y - s * z, t * y * y + c, t * y * z + s * x, 0.0],
            [t * x * z + s * y, t * y * z - s * x, t * z * z + c, 0.0],
            [0.0, 0.0, 0.0, 1.0],
        ])
    }

    fn concat(self, other: Self) -> Self {
        let a: Matrix<4> = self.into();
        Self(*a.multiply(&other.into()).columns())
    }
}

pub const CONSTANTS: ConstantExports = &[(
    "_CATransform3DIdentity",
    HostConstant::Custom(|env| {
        env.mem
            .alloc_and_write(CATransform3D::IDENTITY)
            .cast()
            .cast_const()
    }),
)];

fn CATransform3DIsIdentity(_: &mut Environment, t: CATransform3D) -> bool {
    t == CATransform3D::IDENTITY
}
fn CATransform3DEqualToTransform(_: &mut Environment, a: CATransform3D, b: CATransform3D) -> bool {
    a == b
}
fn CATransform3DMakeTranslation(_: &mut Environment, x: f32, y: f32, z: f32) -> CATransform3D {
    CATransform3D(*Matrix::translate_3d(x, y, z).columns())
}
fn CATransform3DMakeScale(_: &mut Environment, x: f32, y: f32, z: f32) -> CATransform3D {
    CATransform3D([
        [x, 0.0, 0.0, 0.0],
        [0.0, y, 0.0, 0.0],
        [0.0, 0.0, z, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ])
}
fn CATransform3DMakeRotation(
    _: &mut Environment,
    angle: f32,
    x: f32,
    y: f32,
    z: f32,
) -> CATransform3D {
    CATransform3D::rotation(angle, x, y, z)
}
fn CATransform3DConcat(_: &mut Environment, a: CATransform3D, b: CATransform3D) -> CATransform3D {
    a.concat(b)
}
fn CATransform3DTranslate(
    env: &mut Environment,
    t: CATransform3D,
    x: f32,
    y: f32,
    z: f32,
) -> CATransform3D {
    CATransform3DMakeTranslation(env, x, y, z).concat(t)
}
fn CATransform3DScale(
    env: &mut Environment,
    t: CATransform3D,
    x: f32,
    y: f32,
    z: f32,
) -> CATransform3D {
    CATransform3DMakeScale(env, x, y, z).concat(t)
}
fn CATransform3DRotate(
    _: &mut Environment,
    t: CATransform3D,
    angle: f32,
    x: f32,
    y: f32,
    z: f32,
) -> CATransform3D {
    CATransform3D::rotation(angle, x, y, z).concat(t)
}
fn CATransform3DIsAffine(_: &mut Environment, t: CATransform3D) -> bool {
    t.is_affine()
}
fn CATransform3DMakeAffineTransform(_: &mut Environment, t: CGAffineTransform) -> CATransform3D {
    t.into()
}
fn CATransform3DGetAffineTransform(_: &mut Environment, t: CATransform3D) -> CGAffineTransform {
    t.affine()
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(CATransform3DIsIdentity(_)),
    export_c_func!(CATransform3DEqualToTransform(_, _)),
    export_c_func!(CATransform3DMakeTranslation(_, _, _)),
    export_c_func!(CATransform3DMakeScale(_, _, _)),
    export_c_func!(CATransform3DMakeRotation(_, _, _, _)),
    export_c_func!(CATransform3DConcat(_, _)),
    export_c_func!(CATransform3DTranslate(_, _, _, _)),
    export_c_func!(CATransform3DScale(_, _, _, _)),
    export_c_func!(CATransform3DRotate(_, _, _, _, _)),
    export_c_func!(CATransform3DIsAffine(_)),
    export_c_func!(CATransform3DMakeAffineTransform(_)),
    export_c_func!(CATransform3DGetAffineTransform(_)),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotated_axes_and_guest_words() {
        let t = CATransform3D::rotation(std::f32::consts::FRAC_PI_2, 2.0, 0.0, 0.0);
        let matrix: Matrix<4> = t.into();
        let up = matrix.transform([0.0, 1.0, 0.0, 1.0]);
        assert!((up[2] - 1.0).abs() < 1e-6 && up[1].abs() < 1e-6);
        assert!(!t.is_affine());
        let mut regs = [0; 16];
        t.to_regs(&mut regs);
        assert_eq!(CATransform3D::from_regs(&regs), t);
        assert_eq!(
            CATransform3D::rotation(0.8, 0.0, 0.0, 0.0),
            CATransform3D::IDENTITY
        );
    }

    #[test]
    fn affine_concatenation_matches_core_graphics() {
        let shift = CGAffineTransform::make_translation(7.0, 3.0);
        let scale = CGAffineTransform::make_scale(4.0, -2.0);
        let t = CATransform3D::from(shift).concat(scale.into());
        assert!(t.is_affine());
        assert_eq!(t.affine(), shift.concat(scale));
    }
}
