//! DogCut editing engine.
//!
//! This crate has no window, no buttons and no operating-system UI. It owns the
//! project model, media preparation, preview compositing, audio mixing and MP4
//! export. A desktop or Android front end can reuse it.

// Plain pixel-math helpers take many scalar arguments and return complex
// tuples; index loops read better in this code than iterator chains.
#![allow(
    clippy::too_many_arguments,
    clippy::type_complexity,
    clippy::needless_range_loop
)]

pub mod anim;
pub mod captions;
pub mod effects;
pub mod filters;
pub mod stickers;
pub mod tileart;
pub mod transitions;
pub mod art;
pub mod audio;
pub mod export;
pub mod keyer;
pub mod layouts;
pub mod sfx;
pub mod library;
pub mod media;
pub mod model;
pub mod preview;
pub mod process;
pub mod selftest;
pub mod tools;


pub use media::MediaTools;
pub use model::*;
