// A lending library: books and members are classes shared between the catalogue and the
// loan records, so returning a book through one reference is visible through every other.
// Errors carry context; fees are computed from day counts.
// Ownership: object references shared into a second place are passed as `copy` (valid
// Swift 5.9+ on locals and parameters); members are passed `borrowing`.
final class Book {
    let isbn: String
    let title: String
    let author: String
    var borrower: Member?
    var timesLent = 0

    init(isbn: String, title: String, author: String) {
        self.isbn = isbn
        self.title = title
        self.author = author
    }
}

final class Member {
    let name: String
    let limit: Int
    var loans: [Book] = []
    var feesOwed = 0

    init(name: String, limit: Int) {
        self.name = name
        self.limit = limit
    }
}

enum LibraryError: Error, Equatable {
    case noSuchBook(String)
    case alreadyLent(title: String, to: String)
    case limitReached(member: String, limit: Int)
    case notBorrowedBy(String)
    case outstandingFees(Int)
}

struct Loan {
    let book: Book
    let member: Member
    let day: Int
}

final class Library {
    var catalogue: [Book] = []
    var active: [Loan] = []
    var history: [String] = []
    let loanDays = 14
    let feePerDay = 25

    func add(_ book: Book) {
        catalogue.append(book)
    }

    func find(_ isbn: String) throws -> Book {
        guard let b = catalogue.first(where: { $0.isbn == isbn }) else {
            throw LibraryError.noSuchBook(isbn)
        }
        return b
    }

    func lend(_ isbn: String, to member: borrowing Member, on day: Int) throws {
        let book = try find(isbn)
        if let current = book.borrower {
            throw LibraryError.alreadyLent(title: book.title, to: current.name)
        }
        if member.feesOwed > 0 {
            throw LibraryError.outstandingFees(member.feesOwed)
        }
        if member.loans.count >= member.limit {
            throw LibraryError.limitReached(member: member.name, limit: member.limit)
        }
        book.borrower = copy member
        book.timesLent += 1
        member.loans.append(copy book)
        active.append(Loan(book: copy book, member: copy member, day: day))
        history.append("day \(day): \(member.name) borrowed \(book.title)")
    }

    func giveBack(_ isbn: String, from member: borrowing Member, on day: Int) throws -> Int {
        let book = try find(isbn)
        guard let idx = active.firstIndex(where: { $0.book === book && $0.member === member }) else {
            throw LibraryError.notBorrowedBy(member.name)
        }
        let loan = active.remove(at: idx)
        let late = max(0, day - loan.day - loanDays)
        let fee = late * feePerDay
        member.feesOwed += fee
        member.loans.removeAll { $0 === book }
        book.borrower = nil
        history.append("day \(day): \(member.name) returned \(book.title)" + (late > 0 ? " (\(late) days late)" : ""))
        return fee
    }

    func overdue(on day: Int) -> [String] {
        active.filter { day - $0.day > loanDays }
            .map { "\($0.book.title) (\($0.member.name), \(day - $0.day - loanDays)d)" }
    }
}

func cents(_ c: Int) -> String {
    let r = c % 100
    return "$\(c / 100)." + (r < 10 ? "0" : "") + "\(r)"
}

let lib = Library()
lib.add(Book(isbn: "111", title: "Dune", author: "Herbert"))
lib.add(Book(isbn: "222", title: "Emma", author: "Austen"))
lib.add(Book(isbn: "333", title: "Ubik", author: "Dick"))
lib.add(Book(isbn: "444", title: "Kindred", author: "Butler"))

let ana = Member(name: "Ana", limit: 2)
let ben = Member(name: "Ben", limit: 1)

func attempt(_ label: String, _ body: () throws -> Void) {
    do {
        try body()
        print("\(label): ok")
    } catch let e as LibraryError {
        print("\(label): \(e)")
    } catch {
        print("\(label): unexpected")
    }
}

attempt("ana dune") { try lib.lend("111", to: ana, on: 1) }
attempt("ana emma") { try lib.lend("222", to: ana, on: 2) }
attempt("ana ubik") { try lib.lend("333", to: ana, on: 2) }
attempt("ben dune") { try lib.lend("111", to: ben, on: 3) }
attempt("ben ubik") { try lib.lend("333", to: ben, on: 3) }
attempt("ben kindred") { try lib.lend("444", to: ben, on: 4) }
attempt("ben zzz") { try lib.lend("999", to: ben, on: 4) }
print("overdue day 20:", lib.overdue(on: 20))
attempt("ben returns dune") { _ = try lib.giveBack("111", from: ben, on: 20) }
attempt("ana returns dune") { print("  fee", cents(try lib.giveBack("111", from: ana, on: 20))) }
attempt("ben returns ubik") { print("  fee", cents(try lib.giveBack("333", from: ben, on: 30))) }
attempt("ben kindred again") { try lib.lend("444", to: ben, on: 31) }
ben.feesOwed = 0
attempt("ben kindred paid") { try lib.lend("444", to: ben, on: 31) }
print("ana has", ana.loans.map { $0.title }, "owes", cents(ana.feesOwed))
print("ben has", ben.loans.map { $0.title })
let dune = try! lib.find("111")
print(dune.title, "lent", dune.timesLent, "time(s); borrower:", dune.borrower?.name ?? "none")
print("emma borrower:", (try? lib.find("222"))?.borrower?.name ?? "none")
for line in lib.history {
    print(line)
}
print(lib.catalogue.filter { $0.borrower == nil }.map { $0.isbn })
