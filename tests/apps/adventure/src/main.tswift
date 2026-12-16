let script = [
    "look", "take lamp", "north", "pick up the small key", "take heavy rock", "i",
    "drop lamp", "take rock", "drop rock", "take lamp", "n", "up", "take crown", "score",
    "save", "down", "down", "take coin", "take cup", "inventory", "restore", "i",
    "dance", "go west", "d", "take gold coin", "u", "take cup", "score", "s", "s", "quit",
]
let game = Game(world: buildWorld(), turnLimit: 40)
game.run(script)
print("outcome: \(game.outcome), moves \(game.player.moves), score \(game.player.score), lines \(game.log.count)")
var visited = game.world.rooms.values.filter { $0.visits > 0 }.map { $0.id }
visited.sort()
print("visited:", visited)
