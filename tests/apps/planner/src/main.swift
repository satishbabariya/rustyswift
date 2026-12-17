import GraphKit

let manifest = """
# core libraries
base (4):
util (3): base
log (2): base
net (6): util log
db (8) *: util log
crypto (5) *: base
# services
auth (4): crypto db net
api (7): auth net db
web (5): api
cli (3): api util
docs (2):
tests (9): api cli web
"""

let broken = [
    "a (1): b\nb (2): c\nc (3): a\n",
    "a (1): b\n",
    "a (1):\na (2):\n",
    "a 1: \n",
    "x (2)\n",
]

func buildGraph(_ targets: borrowing [Target]) -> Graph<String> {
    var g = Graph<String>()
    for t in borrow targets {
        g.add(copy t.name)
        for d in borrow t.deps { g.connect(copy t.name, copy d) }
    }
    return g
}

func pad(_ s: borrowing String, _ n: Int) -> String {
    s.count >= n ? copy s : s + String(repeating: " ", count: n - s.count)
}

func gantt(_ jobs: borrowing [Job], workers: Int, scale: Int) {
    var span = 0
    for j in borrow jobs { span = max(span, j.end) }
    for w in 0..<workers {
        var row = Array(repeating: Character("."), count: (span + scale - 1) / scale)
        for j in borrow jobs where j.worker == w {
            let letter = j.target.first!.uppercased().first!
            for t in stride(from: j.start, to: j.end, by: scale) {
                row[t / scale] = letter
            }
        }
        print("  w\(w) |" + String(row) + "|")
    }
}

let targets: [Target]
do {
    targets = try parseManifest(manifest)
} catch {
    fatalError("manifest: \(error)")
}
let graph = buildGraph(targets)
print("targets: \(graph.count), edges: \(graph.edgeCount)")

var costs: [String: Int] = [:]
for t in borrow targets { costs[copy t.name] = t.cost }

let order: [String]
do {
    order = try graph.topologicalOrder()
} catch {
    fatalError("unexpected cycle")
}
print("build order: " + order.joined(separator: " "))

do {
    let layers = try graph.layers()
    for (i, layer) in layers.enumerated() {
        print("  layer \(i): " + layer.joined(separator: ", "))
    }
} catch {
    print("no layers")
}

do {
    print("api needs: " + (try graph.dependencies(of: "api")).joined(separator: " "))
    print("crypto is used by: " + graph.dependents(of: "crypto").joined(separator: " "))
    _ = try graph.dependencies(of: "ghost")
} catch GraphError.missing(let n) {
    print("no such target: \(n)")
} catch {
    print("other error")
}

let full: Set<String> = Set(graph.nodes)
let dirty = dirtySet(graph, targets)
print("dirty (\(dirty.count)): " + dirty.sorted().joined(separator: " "))

let (cp, path) = criticalPath(graph, costs: costs, dirty: full, order: order)
print("critical path (clean build): \(cp)s via " + path.joined(separator: " -> "))
let (icp, ipath) = criticalPath(graph, costs: costs, dirty: dirty, order: order)
print("critical path (incremental): \(icp)s via " + ipath.joined(separator: " -> "))

var serial = 0
for t in borrow targets { serial += t.cost }
print("serial clean build: \(serial)s")

for workers in [1, 2, 3, 4] {
    let jobs = simulate(graph, costs: costs, dirty: full, workers: workers)
    var span = 0
    for j in borrow jobs { span = max(span, j.end) }
    print("clean build with \(workers) worker(s): \(span)s")
}

print("incremental build on 2 workers:")
let jobs = simulate(graph, costs: costs, dirty: dirty, workers: 2)
for j in borrow jobs {
    print("  [\(j.start)-\(j.end)] w\(j.worker) " + pad(j.target, 7) + "(\(costs[j.target]!)s)")
}
gantt(jobs, workers: 2, scale: 1)

print("clean build on 3 workers:")
gantt(simulate(graph, costs: costs, dirty: full, workers: 3), workers: 3, scale: 1)

print("-- broken manifests --")
for text in broken {
    let ts: [Target]
    do {
        ts = try parseManifest(text)
    } catch {
        print("manifest error: \(error)")
        continue
    }
    let g = buildGraph(ts)
    do {
        let o = try g.topologicalOrder()
        print("ok: " + o.joined(separator: " "))
    } catch GraphError.cycle(let c) {
        print("cycle: " + c.joined(separator: " -> "))
    } catch {
        print("error")
    }
}
