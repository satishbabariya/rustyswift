// error: value type 'Version' cannot have a stored property that recursively contains it
// Found by rustyswift-fuzz (#362): a struct holding a range of itself is a recursive value type,
// rejected as in Swift. Its default constructs `Version` without `supported:`, which used to
// be inlined forever until rustyswiftc ran out of memory.
struct Version: Comparable {
    let major: Int
    let minor: Int
    static func < (a: Version, b: Version) -> Bool { (a.major, a.minor) < (b.major, b.minor) }
    let supported = Version(major: 1, minor: 2)...Version(major: 2, minor: 0)
}
print(Version(major: 1, minor: 5).major)
