// The structure of an `#if` block.
// error: further conditions after #else are unreachable
// error: unexpected conditional compilation block terminator
// error: extra tokens following conditional compilation directive
// error: expected #else or #endif at end of conditional compilation block
#if FIRST
#else
#elseif SECOND
#endif
#endif
#if FIRST let x = 1
#endif
struct S {
    #else
}
func f() {
    #if FIRST
    print("never closed")
}
