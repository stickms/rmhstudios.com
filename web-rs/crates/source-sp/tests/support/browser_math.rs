//! The `f32` functions of the C library as the WebAssembly build has them (`libm`'s). Rapier finds a body's
//! inertia axes with `f32::acos` and `f32::cos`; the machine's own differ in the last bit now and then, and
//! two worlds part from there. The game runs in the browser, so that is what the recordings hold it to.

#![allow(unsafe_code)]

macro_rules! from_libm {
    ($($name:ident($($arg:ident),*);)*) => {$(
        #[unsafe(no_mangle)]
        extern "C" fn $name($($arg: f32),*) -> f32 {
            libm::$name($($arg),*)
        }
    )*};
}

from_libm! {
    acosf(x);
    asinf(x);
    atan2f(y, x);
    atanf(x);
    cosf(x);
    expf(x);
    logf(x);
    powf(x, y);
    sinf(x);
    tanf(x);
}
