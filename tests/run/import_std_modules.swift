// Every std module that `import` treats as a module below the first level (`STD_MODULES` in
// lower/item.rs, #427): each import is a glob, so a module a toolchain update removes fails here.
import std.collections.binary_heap
import std.collections.btree_map
import std.collections.btree_set
import std.collections.hash_map
import std.collections.hash_set
import std.collections.linked_list
import std.collections.vec_deque
import std.f32.consts
import std.f64.consts
import std.io.prelude
import std.os.fd
import std.os.raw
import std.os.unix
import std.os.unix.ffi
import std.os.unix.fs
import std.os.unix.net
import std.os.unix.process
import std.sync.atomic
import std.sync.mpsc
import core.cell

print(std.f64.consts.PI > 3.14, std.f64.consts.E > 2.71)
