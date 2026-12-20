import std.fs
import std.path.Path
import std.path.PathBuf

/// A file or a directory with everything under it.
indirect enum Node {
    case file(name: String, size: Int)
    case dir(name: String, children: [Node])

    var name: String {
        switch self {
        case .file(let name, _), .dir(let name, _): return name
        }
    }

    /// The bytes of the file, or of every file under the directory.
    var size: Int {
        switch self {
        case .file(_, let size): return size
        case .dir(_, let children): return children.reduce(0) { $0 + $1.size }
        }
    }

    var fileCount: Int {
        switch self {
        case .file: return 1
        case .dir(_, let children): return children.reduce(0) { $0 + $1.fileCount }
        }
    }
}

enum WalkError: Error, CustomStringConvertible {
    case io(path: String, kind: String)

    var description: String {
        switch self {
        case .io(let path, let kind): return "\(path): \(kind)"
        }
    }
}

/// The name of the last component of `p`.
func baseName(_ p: borrowing Path) -> String {
    guard let n = p.file_name() else { return p.display().to_string() }
    return n.to_string_lossy().to_string()
}

/// Reads the tree at `path`. Children are sorted by size, largest first, then by name.
func walk(_ path: borrowing Path) throws(WalkError) -> Node {
    let where_ = path.display().to_string()
    do {
        let meta = try fs.metadata(path)
        if !meta.is_dir() {
            return .file(name: baseName(path), size: Int(meta.len()))
        }
        var children: [Node] = []
        for entry in try fs.read_dir(path) {
            let child = (try entry).path()
            children.append(try walk(borrow child))
        }
        children.sort { $0.size != $1.size ? $0.size > $1.size : $0.name < $1.name }
        return .dir(name: baseName(path), children: children)
    } catch let e as WalkError {
        throw e
    } catch let e as std.io.Error {
        throw WalkError.io(path: where_, kind: "\(e.kind())")
    } catch {
        throw WalkError.io(path: where_, kind: "\(error)")
    }
}
