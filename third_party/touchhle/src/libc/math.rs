/*
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/.
 */
//! `math.h`

use crate::dyld::{export_c_func, export_c_func_aliased, FunctionExports};
use crate::libc::errno::set_errno;
use crate::mem::{ConstPtr, MutPtr};
use crate::Environment;
use std::num::FpCategory;

// TODO: move to `fenv.h`
type FERoundingDirection = i32;
const FE_TONEAREST: FERoundingDirection = 0x000000;
const FE_UPWARD: FERoundingDirection = 0x400000;
const FE_DOWNWARD: FERoundingDirection = 0x800000;
const FE_TOWARDZERO: FERoundingDirection = 0xc00000;

#[derive(Default)]
pub struct State {
    rounding_direction: FERoundingDirection,
}

// The sections in this file are organized to match the C standard.

// FIXME: Many functions in this file should theoretically set errno or affect
//        the floating-point environment. We're hoping apps won't rely on that.

fn abs(_env: &mut Environment, arg: i32) -> i32 {
    arg.abs()
}
fn fabs(_env: &mut Environment, arg: f64) -> f64 {
    arg.abs()
}

// Trigonometric functions

fn sin(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sin()
}
fn sinf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sin()
}
fn cos(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.cos()
}
fn cosf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.cos()
}
fn tan(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.tan()
}
fn tanf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.tan()
}

fn asin(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.asin()
}
fn asinf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.asin()
}
fn acos(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.acos()
}
fn acosf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.acos()
}
fn atan(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.atan()
}
fn atanf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.atan()
}

fn atan2f(env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1.atan2(arg2)
}
fn atan2(env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1.atan2(arg2)
}

// Hyperbolic functions

fn sinh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sinh()
}
fn sinhf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sinh()
}
fn cosh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.cosh()
}
fn coshf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.cosh()
}
fn tanh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.tanh()
}
fn tanhf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.tanh()
}

fn asinh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.asinh()
}
fn asinhf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.asinh()
}
fn acosh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.acosh()
}
fn acoshf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.acosh()
}
fn atanh(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.atanh()
}
fn atanhf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.atanh()
}

// Exponential and logarithmic functions
// TODO: implement the rest
fn log(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ln()
}
fn logf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ln()
}
fn log1p(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ln_1p()
}
fn log1pf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ln_1p()
}
fn log2(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.log2()
}
fn log2f(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.log2()
}
fn log10(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.log10()
}
fn log10f(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.log10()
}
fn exp(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp()
}
fn expf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp()
}
fn expm1(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp_m1()
}
fn expm1f(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp_m1()
}
fn exp2(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp2()
}
fn exp2f(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.exp2()
}
fn ldexp(env: &mut Environment, arg: f64, n: i32) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    assert!(!arg.is_infinite()); // TODO

    arg * 2f64.powf(n as _)
}
fn ldexpf(env: &mut Environment, arg: f32, n: i32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    assert!(!arg.is_infinite()); // TODO

    arg * 2f32.powf(n as _)
}
fn frexpf(env: &mut Environment, arg: f32, exp: MutPtr<i32>) -> f32 {
    frexp(env, arg.into(), exp) as f32
}
fn frexp(env: &mut Environment, arg: f64, exp: MutPtr<i32>) -> f64 {
    if arg == 0.0 {
        env.mem.write(exp, 0);
        return 0.0;
    }
    if arg < 0.0 {
        return -frexp(env, -arg, exp);
    }
    let b = arg.log2().floor() as i32 + 1;
    env.mem.write(exp, b);
    let frac = arg / 2f64.powi(b);
    assert!((0.5..1.0).contains(&frac), "arg {arg}, b {b}, frac {frac}");
    frac
}

// Power functions
// TODO: implement the rest
fn pow(env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1.powf(arg2)
}
fn powf(env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1.powf(arg2)
}
fn sqrt(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sqrt()
}
fn sqrtf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.sqrt()
}

// Nearest integer functions
// TODO: implement the rest
fn ceil(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ceil()
}
fn ceilf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.ceil()
}
fn floor(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.floor()
}
fn floorf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.floor()
}
fn round(env: &mut Environment, arg: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.round()
}
fn roundf(env: &mut Environment, arg: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.round()
}
fn lround(env: &mut Environment, arg: f64) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.max(i32::MIN as f64).min(i32::MAX as f64).round() as i32
}
fn lroundf(env: &mut Environment, arg: f32) -> i32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.max(i32::MIN as f32).min(i32::MAX as f32).round() as i32
}
fn llround(env: &mut Environment, arg: f64) -> i64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.max(i64::MIN as f64).min(i64::MAX as f64).round() as i64
}
fn llroundf(env: &mut Environment, arg: f32) -> i64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg.max(i64::MIN as f32).min(i64::MAX as f32).round() as i64
}
fn trunc(_env: &mut Environment, arg: f64) -> f64 {
    arg.trunc()
}
fn truncf(_env: &mut Environment, arg: f32) -> f32 {
    arg.trunc()
}
fn modf(env: &mut Environment, val: f64, iptr: MutPtr<f64>) -> f64 {
    let ivalue = trunc(env, val);
    env.mem.write(iptr, ivalue);
    val - ivalue
}
fn modff(env: &mut Environment, val: f32, iptr: MutPtr<f32>) -> f32 {
    let ivalue = truncf(env, val);
    env.mem.write(iptr, ivalue);
    val - ivalue
}
fn round_in_direction(arg: f64, direction: FERoundingDirection) -> f64 {
    match direction {
        FE_TONEAREST => arg.round_ties_even(),
        FE_UPWARD => arg.ceil(),
        FE_DOWNWARD => arg.floor(),
        FE_TOWARDZERO => arg.trunc(),
        _ => unreachable!(),
    }
}

fn nearbyint(env: &mut Environment, arg: f64) -> f64 {
    round_in_direction(arg, env.libc_state.math.rounding_direction)
}
fn nearbyintf(env: &mut Environment, arg: f32) -> f32 {
    nearbyint(env, arg.into()) as f32
}

fn rint(env: &mut Environment, arg: f64) -> f64 {
    // The guest does not yet record the inexact exception for rint.
    nearbyint(env, arg)
}
fn rintf(env: &mut Environment, arg: f32) -> f32 {
    nearbyintf(env, arg)
}
fn lrint(env: &mut Environment, arg: f64) -> i32 {
    nearbyint(env, arg) as i32
}
fn lrintf(env: &mut Environment, arg: f32) -> i32 {
    lrint(env, arg.into())
}
fn llrint(env: &mut Environment, arg: f64) -> i64 {
    nearbyint(env, arg) as i64
}
fn llrintf(env: &mut Environment, arg: f32) -> i64 {
    llrint(env, arg.into())
}

// Rounding direction
fn fegetround(env: &mut Environment) -> i32 {
    env.libc_state.math.rounding_direction
}
fn fesetround(env: &mut Environment, round: i32) -> i32 {
    match round {
        FE_TONEAREST | FE_TOWARDZERO | FE_DOWNWARD | FE_UPWARD => {
            env.libc_state.math.rounding_direction = round;
            0
        }
        _ => 1,
    }
}

#[test]
fn directed_integer_rounding() {
    for (direction, positive, negative) in [
        (FE_TONEAREST, 2.0, -2.0),
        (FE_TOWARDZERO, 2.0, -2.0),
        (FE_UPWARD, 3.0, -2.0),
        (FE_DOWNWARD, 2.0, -3.0),
    ] {
        assert_eq!(round_in_direction(2.5, direction), positive);
        assert_eq!(round_in_direction(-2.5, direction), negative);
        assert_eq!(
            round_in_direction(-0.0, direction).to_bits(),
            (-0.0f64).to_bits()
        );
        assert!(round_in_direction(f64::NAN, direction).is_nan());
        assert_eq!(round_in_direction(f64::INFINITY, direction), f64::INFINITY);
    }
    assert_eq!(round_in_direction(-3.5, FE_TONEAREST), -4.0);
    assert_eq!(round_in_direction(-3.9, FE_TOWARDZERO), -3.0);
}

// Remainder functions
// TODO: implement the rest
fn fmod(env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1 % arg2
}
fn fmodf(env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    // TODO: handle errno properly
    set_errno(env, 0);

    arg1 % arg2
}

// Maximum, minimum and positive difference functions
// TODO: implement fdim
fn fmax(_env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    arg1.max(arg2)
}
fn fmaxf(_env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    arg1.max(arg2)
}
fn fmin(_env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    arg1.min(arg2)
}
fn fminf(_env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    arg1.min(arg2)
}

// Other
fn nan(_env: &mut Environment, _tag: ConstPtr<u8>) -> f64 {
    // The payload is implementation-defined; all tag strings produce a quiet
    // NaN. The double return ABI matters even when the caller ignores payloads.
    f64::NAN
}
fn nanf(_env: &mut Environment, _tag: ConstPtr<u8>) -> f32 {
    f32::NAN
}

fn remainder(_env: &mut Environment, x: f64, y: f64) -> f64 {
    libm::remainder(x, y)
}

fn tgamma(_env: &mut Environment, x: f64) -> f64 {
    libm::tgamma(x)
}

fn hypot(_env: &mut Environment, arg1: f64, arg2: f64) -> f64 {
    // Squaring first overflows/underflows even for representable results.
    arg1.hypot(arg2)
}

fn hypotf(_env: &mut Environment, arg1: f32, arg2: f32) -> f32 {
    arg1.hypot(arg2)
}

/// This alias is for readability, POSIX just uses `int`.
type GuestFPCategory = i32;
const FP_NAN: GuestFPCategory = 1;
const FP_INFINITE: GuestFPCategory = 2;
const FP_ZERO: GuestFPCategory = 3;
const FP_NORMAL: GuestFPCategory = 4;
const FP_SUBNORMAL: GuestFPCategory = 5;

fn __fpclassifyf(_env: &mut Environment, arg: f32) -> GuestFPCategory {
    fp_category(arg.classify())
}
fn __fpclassify(_env: &mut Environment, arg: f64) -> GuestFPCategory {
    fp_category(arg.classify())
}
fn fp_category(category: FpCategory) -> GuestFPCategory {
    match category {
        FpCategory::Nan => FP_NAN,
        FpCategory::Infinite => FP_INFINITE,
        FpCategory::Zero => FP_ZERO,
        FpCategory::Normal => FP_NORMAL,
        FpCategory::Subnormal => FP_SUBNORMAL,
    }
}

pub const FUNCTIONS: FunctionExports = &[
    export_c_func!(abs(_)),
    export_c_func!(fabs(_)),
    // Trigonometric functions
    export_c_func!(sin(_)),
    export_c_func!(sinf(_)),
    export_c_func!(cos(_)),
    export_c_func!(cosf(_)),
    export_c_func!(tan(_)),
    export_c_func!(tanf(_)),
    export_c_func!(asin(_)),
    export_c_func!(asinf(_)),
    export_c_func!(acos(_)),
    export_c_func!(acosf(_)),
    export_c_func!(atan(_)),
    export_c_func!(atanf(_)),
    export_c_func!(atan2(_, _)),
    export_c_func!(atan2f(_, _)),
    // Hyperbolic functions
    export_c_func!(sinh(_)),
    export_c_func!(sinhf(_)),
    export_c_func!(cosh(_)),
    export_c_func!(coshf(_)),
    export_c_func!(tanh(_)),
    export_c_func!(tanhf(_)),
    export_c_func!(asinh(_)),
    export_c_func!(asinhf(_)),
    export_c_func!(acosh(_)),
    export_c_func!(acoshf(_)),
    export_c_func!(atanh(_)),
    export_c_func!(atanhf(_)),
    // Exponential and logarithmic functions
    export_c_func!(log(_)),
    export_c_func!(logf(_)),
    export_c_func!(log1p(_)),
    export_c_func!(log1pf(_)),
    export_c_func!(log2(_)),
    export_c_func!(log2f(_)),
    export_c_func!(log10(_)),
    export_c_func!(log10f(_)),
    export_c_func!(exp(_)),
    export_c_func!(expf(_)),
    export_c_func!(expm1(_)),
    export_c_func!(expm1f(_)),
    export_c_func!(exp2(_)),
    export_c_func!(exp2f(_)),
    export_c_func!(ldexp(_, _)),
    export_c_func!(ldexpf(_, _)),
    export_c_func!(frexpf(_, _)),
    export_c_func!(frexp(_, _)),
    // Power functions
    export_c_func!(pow(_, _)),
    export_c_func!(powf(_, _)),
    export_c_func!(sqrt(_)),
    export_c_func!(sqrtf(_)),
    // Nearest integer functions
    export_c_func!(ceil(_)),
    export_c_func!(ceilf(_)),
    export_c_func!(floor(_)),
    export_c_func!(floorf(_)),
    export_c_func!(round(_)),
    export_c_func!(roundf(_)),
    export_c_func!(lround(_)),
    export_c_func!(lroundf(_)),
    export_c_func!(llround(_)),
    export_c_func!(llroundf(_)),
    export_c_func!(trunc(_)),
    export_c_func!(truncf(_)),
    export_c_func!(modf(_, _)),
    export_c_func!(modff(_, _)),
    export_c_func!(nearbyint(_)),
    export_c_func!(nearbyintf(_)),
    export_c_func!(rint(_)),
    export_c_func!(rintf(_)),
    export_c_func!(lrint(_)),
    export_c_func!(lrintf(_)),
    export_c_func!(llrint(_)),
    export_c_func!(llrintf(_)),
    // Rounding direction
    export_c_func!(fegetround()),
    export_c_func!(fesetround(_)),
    // Remainder functions
    export_c_func!(fmod(_, _)),
    export_c_func!(fmodf(_, _)),
    // Maximum, minimum and positive difference functions
    export_c_func!(fmax(_, _)),
    export_c_func!(fmaxf(_, _)),
    export_c_func!(fmin(_, _)),
    export_c_func!(fminf(_, _)),
    // Other
    export_c_func!(nan(_)),
    export_c_func!(nanf(_)),
    export_c_func!(remainder(_, _)),
    export_c_func!(tgamma(_)),
    export_c_func!(hypot(_, _)),
    export_c_func!(hypotf(_, _)),
    export_c_func!(__fpclassifyf(_)),
    export_c_func!(__fpclassify(_)),
    // On ARM Darwin, long double has the same representation and ABI as double.
    export_c_func_aliased!("fabsl", fabs(_)),
    export_c_func_aliased!("sinl", sin(_)),
    export_c_func_aliased!("cosl", cos(_)),
    export_c_func_aliased!("tanl", tan(_)),
    export_c_func_aliased!("asinl", asin(_)),
    export_c_func_aliased!("acosl", acos(_)),
    export_c_func_aliased!("atanl", atan(_)),
    export_c_func_aliased!("atan2l", atan2(_, _)),
    export_c_func_aliased!("sinhl", sinh(_)),
    export_c_func_aliased!("coshl", cosh(_)),
    export_c_func_aliased!("tanhl", tanh(_)),
    export_c_func_aliased!("asinhl", asinh(_)),
    export_c_func_aliased!("acoshl", acosh(_)),
    export_c_func_aliased!("atanhl", atanh(_)),
    export_c_func_aliased!("logl", log(_)),
    export_c_func_aliased!("log1pl", log1p(_)),
    export_c_func_aliased!("log2l", log2(_)),
    export_c_func_aliased!("log10l", log10(_)),
    export_c_func_aliased!("expl", exp(_)),
    export_c_func_aliased!("expm1l", expm1(_)),
    export_c_func_aliased!("exp2l", exp2(_)),
    export_c_func_aliased!("ldexpl", ldexp(_, _)),
    export_c_func_aliased!("frexpl", frexp(_, _)),
    export_c_func_aliased!("powl", pow(_, _)),
    export_c_func_aliased!("sqrtl", sqrt(_)),
    export_c_func_aliased!("ceill", ceil(_)),
    export_c_func_aliased!("floorl", floor(_)),
    export_c_func_aliased!("roundl", round(_)),
    export_c_func_aliased!("lroundl", lround(_)),
    export_c_func_aliased!("llroundl", llround(_)),
    export_c_func_aliased!("truncl", trunc(_)),
    export_c_func_aliased!("modfl", modf(_, _)),
    export_c_func_aliased!("nearbyintl", nearbyint(_)),
    export_c_func_aliased!("rintl", rint(_)),
    export_c_func_aliased!("lrintl", lrint(_)),
    export_c_func_aliased!("llrintl", llrint(_)),
    export_c_func_aliased!("fmodl", fmod(_, _)),
    export_c_func_aliased!("remainderl", remainder(_, _)),
    export_c_func_aliased!("fminl", fmin(_, _)),
    export_c_func_aliased!("fmaxl", fmax(_, _)),
    export_c_func_aliased!("hypotl", hypot(_, _)),
    export_c_func_aliased!("tgammal", tgamma(_)),
    (
        "___fpclassifyl",
        &(__fpclassify as fn(&mut Environment, _) -> _),
    ),
];
