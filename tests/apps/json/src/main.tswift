import JSONKit

func section(_ title: String) {
    print("")
    print("## " + title)
}

// 1. parse and pretty-print
let inventory: JSON
do {
    inventory = try parse(inventoryText)
} catch {
    fatalError("inventory: \(error)")
}
section("pretty (indent 2)")
print(PrettyPrinter().print(inventory))

let config: JSON
do {
    config = try parse(configText)
} catch {
    fatalError("config: \(error)")
}
section("pretty (indent 4, sorted keys)")
print(PrettyPrinter(indent: 4, width: 40, sortKeys: true).print(config))
section("compact")
print(compact(config))

// 2. round trip: printing and parsing again gives the same value
section("round trip")
for (name, doc) in [("inventory", copy inventory), ("config", copy config)] {
    let again = try? parse(PrettyPrinter().print(doc))
    let again2 = try? parse(compact(doc))
    print(name, again == doc, again2 == doc)
}

// 3. queries
section("queries")
let paths = ["store", "address.city", "items[2].name", "items[1].price", "hours[2][1]",
             "servers[0].port", "items[9].name", "address.country", "tags[1", "limits.paths.log"]
for path in paths {
    let root = path.hasPrefix("servers") || path.hasPrefix("limits") ? copy config : copy inventory
    do {
        let v = try lookup(root, copy path)
        print(pad(path, 18), "=", compact(v), "(\(v.kind))")
    } catch PathError.missing(let at) {
        print(pad(path, 18), "missing at", at)
    } catch {
        print(pad(path, 18), "error:", error)
    }
}

// 4. shape
section("shape")
for (name, doc) in [("inventory", copy inventory), ("config", copy config)] {
    let s = measure(doc)
    print("\(name): \(s.nodes) nodes, depth \(s.depth), \(s.strings) strings, \(s.numbers) numbers, longest key '\(s.longestKey)'")
}
let leaves = leafPaths(config)
print("config leaves (\(leaves.count)):", leaves.joined(separator: " "))

// 5. errors
section("errors")
for text in brokenTexts {
    do {
        let v = try parse(copy text)
        print("parsed?!", compact(v))
    } catch {
        print(pad(text, 24), "->", error.description)
    }
}

// 6. report
section("report")
inventoryReport(inventory)
