// error: 'isolated' parameter type 'Int' does not conform to 'Actor' or 'DistributedActor'
// error: call to actor-isolated global function 'total' in a synchronous nonisolated context
// error: expression is 'async' but is not marked with 'await'
actor Counter { var value = 0 }
func total(_ c: isolated Counter) -> Int { c.value }
func twice(_ x: isolated Int) -> Int { x * 2 }
func peek(_ c: Counter) -> Int { total(c) }
func later(_ c: Counter) async -> Int { total(c) }
