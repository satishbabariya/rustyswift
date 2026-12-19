// flags: -O -D FIRST -DSECOND
// An optimized build has no `DEBUG`; `-D NAME` and `-DNAME` set custom conditions.
// warning: unknown operating system for build configuration 'os'
// warning: did you mean 'Linux'?
// warning: unknown architecture for build configuration 'arch'
// warning: did you mean 'x86_64'?
#if DEBUG
print("debug")
#else
print("release")
#endif
#if FIRST && SECOND && !THIRD
print("first and second")
#endif
// an unknown name is a warning, and false
#if os(linux) || arch(amd64)
print("never")
#else
print("unknown names are false")
#endif
