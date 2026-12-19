import Keys

struct Row: Identifiable { let key: Int }
print(keys([Row(key: 3), Row(key: 8)]))
