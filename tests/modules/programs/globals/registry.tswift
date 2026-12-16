func makeRegistry() -> [String] {
    print("registry initialized")
    return ["cat"]
}

var registry: [String] = makeRegistry()
private var adds = 0

func register(_ name: String) {
    registry.append(name)
    adds += 1
    hit()
}

func registryCount() -> Int { adds }
