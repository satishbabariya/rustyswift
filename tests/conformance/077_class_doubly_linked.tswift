// A doubly linked list of class nodes: strong `next`, weak `prev`, deinit as nodes are released.
final class Node {
    let value: Int
    var next: Node?
    weak var prev: Node?

    init(_ value: Int) {
        self.value = value
    }

    deinit {
        print("free \(value)")
    }
}

final class DList {
    var head: Node?
    var tail: Node?
    var count = 0

    func append(_ v: Int) {
        let n = Node(v)
        if let t = tail {
            t.next = copy n
            n.prev = t
            tail = n
        } else {
            head = copy n
            tail = n
        }
        count += 1
    }

    func forward() -> [Int] {
        var out: [Int] = []
        var cur = head
        while let c = cur {
            out.append(c.value)
            cur = c.next
        }
        return out
    }

    func backward() -> [Int] {
        var out: [Int] = []
        var cur = tail
        while let c = cur {
            out.append(c.value)
            cur = c.prev
        }
        return out
    }

    func removeFirst() -> Int? {
        guard let h = head else { return nil }
        head = h.next
        if let nh = head {
            nh.prev = nil
        } else {
            tail = nil
        }
        count -= 1
        return h.value
    }
}

func demo() {
    let list = DList()
    for v in 1...4 {
        list.append(v * 10)
    }
    print(list.forward(), list.backward(), list.count)
    print(list.removeFirst()!)
    print(list.forward(), list.backward(), list.count)
    print(list.head!.prev == nil, list.tail!.prev!.value)
    list.tail = nil
    print("tail dropped")
    list.head = nil
    print("cleared", list.forward())
}

demo()
print("end")
