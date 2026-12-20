import std.cmp.Reverse
import std.collections.BinaryHeap
import std.collections.HashMap
import std.env
import std.fs
import std.process

/// Sizes in a short human form: bytes below 1 KiB, else one decimal of KiB.
func human(_ n: Int) -> String {
    n < 1024 ? "\(n) B" : "\(Double(n * 10 / 1024) / 10) KiB"
}

/// Prints the tree, directories with their totals, to `depth` levels.
func show(_ node: Node, indent: String = "", depth: Int) {
    switch node {
    case .file(let name, let size):
        print("\(human(size), format: ">9")  \(indent)\(name)")
    case .dir(let name, let children):
        print("\(human(node.size), format: ">9")  \(indent)\(indent.isEmpty ? "root" : name)/ (\(node.fileCount) files)")
        if depth > 0 {
            for c in children {
                show(c, indent: indent + "  ", depth: depth - 1)
            }
        }
    }
}

/// Every file with its path relative to the root.
func files(_ node: Node, prefix: String, into out: inout [(String, Int)]) {
    switch node {
    case .file(let name, let size):
        out.append((prefix + name, size))
    case .dir(let name, let children):
        for c in children {
            files(c, prefix: prefix + name + "/", into: &out)
        }
    }
}

// a sample tree to walk
let root = env.temp_dir().join("dirsize-\(process.id())")
let layout: [(String, Int)] = [
    ("src/main.swift", 1800), ("src/util/strings.swift", 640), ("src/util/math.swift", 640),
    ("docs/guide.md", 5000), ("docs/img/logo.png", 12000), ("README.md", 300),
    ("build/out.bin", 2048), ("build/cache/a.o", 700), ("build/cache/b.o", 900), ("empty/.keep", 0),
]
for (rel, size) in layout {
    let p = root.join(rel)
    try fs.create_dir_all(p.parent().unwrap())
    try fs.write(p, String(repeating: "x", count: size))
}

let tree = try walk(borrow root)
print("== tree ==")
show(tree, depth: 2)

print("== largest files ==")
var all: [(String, Int)] = []
files(tree, prefix: "", into: &all)
var heap = BinaryHeap<(Int, Reverse<String>)>()
for (path, size) in all {
    heap.push((size, Reverse(path.replacing(tree.name, with: "root"))))
}
for _ in 0..<3 {
    if let (size, path) = heap.pop() {
        print("\(size, format: ">6")  \(path.0)")
    }
}

print("== by extension ==")
struct Tally {
    var count = 0
    var bytes = 0
}
var byExt = HashMap<String, Tally>()
for (path, size) in all {
    let ext = path.split(separator: ".").count > 1 ? String(path.split(separator: ".").last!) : "-"
    let e = byExt.entry(ext).or_insert(Tally())
    e.count += 1
    e.bytes += size
}
var exts: [(String, Int, Int)] = []
for (ext, v) in byExt.iter() {
    exts.append((copy ext, v.count, v.bytes))
}
exts.sort { $0.2 != $1.2 ? $0.2 > $1.2 : $0.0 < $1.0 }
for (ext, count, bytes) in exts {
    print("\(ext, format: "<6") \(count, format: ">2") files \(human(bytes), format: ">9")")
}

print("== errors ==")
do {
    _ = try walk(borrow root.join("missing"))
} catch {
    print(String(describing: error).replacing(root.display().to_string(), with: "root"))
}

try fs.remove_dir_all(borrow root)
print("removed: \(!root.exists())")
