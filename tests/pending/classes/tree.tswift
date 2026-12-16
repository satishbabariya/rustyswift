// A tree whose nodes own their children and point back to their parent weakly.

final class TreeNode {
    let name: String
    weak var parent: TreeNode?
    var children: [TreeNode] = []

    init(name: String) {
        self.name = name
    }

    func add(_ child: TreeNode) {
        child.parent = self
        children.append(child)
    }

    var path: String {
        if let parent = parent {
            return parent.path + "/" + name
        }
        return name
    }

    var depth: Int {
        var d = 0
        var cursor = parent
        while let node = cursor {
            d += 1
            cursor = node.parent
        }
        return d
    }

    deinit {
        print("drop \(name)")
    }
}

func run() {
    let root = TreeNode(name: "root")
    let usr = TreeNode(name: "usr")
    let bin = TreeNode(name: "bin")
    root.add(copy usr)
    usr.add(copy bin)
    root.add(TreeNode(name: "etc"))
    print(bin.path, bin.depth)
    print(root.children.count, usr.children.count)
    print(usr.parent === root, root.parent == nil)
}

run()
print("done")
