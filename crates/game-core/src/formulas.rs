//! 固定参照元に基づく計算を、現行ゲームルールから分離して置く。
//!
//! これらはstandalone APIであり、進行、戦闘、save、Lua routine、Godot projectionには
//! まだ接続していない。

pub mod pre_renewal;
