// serde's helper attributes in rustyswift syntax: `@serde(label: value)` is `#[serde(label = value)]`,
// on the type, on stored properties and on enum cases.
import serde
import serde_json.to_string
import serde_json.from_str

@derive(Serialize, Deserialize)
@serde(rename_all: "camelCase")
struct User {
    var userName: String
    @serde(rename: "id")
    var userId: Int
    @serde(default)
    var nickname: String
    @serde(skip_serializing_if: "Option::is_none")
    var email: String?
}

@derive(Serialize, Deserialize)
@serde(tag: "kind")
enum Event {
    @serde(rename: "login")
    case logIn(user: String)
    @serde(rename: "logout", alias: "bye")
    case logOut(user: String)
}

let u = User(userName: "ann", userId: 7, nickname: "", email: nil)
print(to_string(borrow u).unwrap())
let back: User = from_str("{\"userName\":\"bob\",\"id\":3}").unwrap()
print(back.userName, back.userId, back.nickname.isEmpty, back.email == nil)

print(to_string(borrow Event.logIn(user: "ann")).unwrap())
let e: Event = from_str("{\"kind\":\"bye\",\"user\":\"bob\"}").unwrap()
switch e {
case .logIn(let user): print("in", user)
case .logOut(let user): print("out", user)
}
