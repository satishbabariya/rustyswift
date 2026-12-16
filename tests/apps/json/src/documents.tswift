/// Sample documents the tool works on.
let inventoryText = """
{
  "store": "North Branch",
  "open": true,
  "rating": 4.5,
  "address": { "street": "12 Elm St", "city": "Springfield", "zip": "01101" },
  "tags": ["books", "music", "games"],
  "items": [
    { "sku": "B-100", "name": "Atlas of Rivers", "price": 24.99, "qty": 3, "kind": "book" },
    { "sku": "M-220", "name": "Night Songs", "price": 12, "qty": 0, "kind": "music" },
    { "sku": "G-310", "name": "Tile Quest", "price": 39.5, "qty": 7, "kind": "game" },
    { "sku": "B-101", "name": "The \\"Quiet\\" Sea", "price": 18.25, "qty": 12, "kind": "book" }
  ],
  "manager": null,
  "hours": [[9, 17], [9, 17], [10, 14]]
}
"""

let configText = """
{"version":3,"debug":false,"servers":[{"host":"alpha","port":8080,"weights":[1,2,3]},{"host":"beta","port":8081,"weights":[]}],"limits":{"cpu":0.75,"memory":2048,"paths":{"log":"/var/log/app","tmp":"/tmp"}},"motd":"line one\\nline two"}
"""

let brokenTexts = [
    "{\"a\": 1,}",
    "[1, 2",
    "{\"a\" 1}",
    "[1, -]",
    "{\"s\": \"bad \\q escape\"}",
    "[true, false] extra",
    "nul",
]
