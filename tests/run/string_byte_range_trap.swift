// trap: String byte offset is out of bounds or not on a character boundary
// A byte offset inside a character cannot slice a String (#445, #440)
let word = "héllo"
let e = word.find("é").unwrap() + 1
print("before")
print(word[bytes: e...])
