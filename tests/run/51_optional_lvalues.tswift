// Mutation through `?` and `!` in an assignment target or a mutating call (#135).
struct Task {
    var hours: Int
    mutating func double() { hours *= 2 }
}
struct Player {
    var name: String
    var inventory: [String]
    var best: Task?
}
var board: [String: [Task]] = ["doing": [Task(hours: 2)], "todo": [Task(hours: 1), Task(hours: 3)]]
board["doing"]?[0].hours *= 10
board["todo"]?.removeFirst()
board["missing"]?.removeFirst()
board["missing"]?[0].hours = 99
board["todo"]?[0].double()
print(board["doing"]![0].hours, board["todo"]!.count, board["todo"]![0].hours, board["missing"] == nil)

var counter: Int? = 5
counter? += 1
counter! += 10
var none: Int? = nil
none? += 1
print(counter!, none == nil)

var registry: [String: Player] = ["ann": Player(name: "Ann", inventory: ["map", "key"], best: nil)]
registry["ann"]?.inventory.removeAll()
registry["ann"]?.inventory.append("lamp")
registry["ann"]?.best = Task(hours: 4)
registry["ann"]?.best?.hours += 1
registry["ann"]!.name += "!"
print(registry["ann"]!.name, registry["ann"]!.inventory, registry["ann"]!.best!.hours)

var maybe: Player? = Player(name: "Bo", inventory: [], best: Task(hours: 1))
maybe?.inventory.append("rope")
maybe!.best!.hours *= 7
maybe?.best?.double()
print(maybe!.inventory, maybe!.best!.hours)
