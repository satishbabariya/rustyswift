protocol Shape { func scaled(by f: Double) -> Self; var area: Double { get } }
extension Shape { func bigger() -> Self { scaled(by: 2) }
  func biggest() -> Self { self.scaled(by: 3) } }
struct Sq: Shape { let s: Double; var area: Double { s * s }; func scaled(by f: Double) -> Sq { Sq(s: s * f) } }
print(Sq(s: 1).bigger().area, Sq(s: 1).biggest().area)
