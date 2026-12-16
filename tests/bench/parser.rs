// recursive-descent parser: tokenize arithmetic expressions into an enum, parse them into a
// boxed tree, and evaluate the tree.
#[derive(Clone, Copy, PartialEq)]
enum Token {
    Number(i64),
    Plus, Minus, Star, Slash, LParen, RParen,
}

enum Node {
    Number(i64),
    Binary(char, Box<Node>, Box<Node>),
    Negate(Box<Node>),
}

fn tokenize(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut value = 0;
    let mut in_number = false;
    for c in text.chars() {
        if let Some(d) = c.to_digit(10) {
            value = value * 10 + d as i64;
            in_number = true;
            continue;
        }
        if in_number {
            tokens.push(Token::Number(value));
            value = 0;
            in_number = false;
        }
        match c {
            '+' => tokens.push(Token::Plus),
            '-' => tokens.push(Token::Minus),
            '*' => tokens.push(Token::Star),
            '/' => tokens.push(Token::Slash),
            '(' => tokens.push(Token::LParen),
            ')' => tokens.push(Token::RParen),
            _ => {}
        }
    }
    if in_number {
        tokens.push(Token::Number(value));
    }
    tokens
}

struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    fn peek(&self) -> Option<Token> {
        self.tokens.get(self.pos).copied()
    }

    fn expression(&mut self) -> Node {
        let mut left = self.term();
        while let Some(t @ (Token::Plus | Token::Minus)) = self.peek() {
            self.pos += 1;
            let right = self.term();
            left = Node::Binary(if t == Token::Plus { '+' } else { '-' }, Box::new(left), Box::new(right));
        }
        left
    }

    fn term(&mut self) -> Node {
        let mut left = self.factor();
        while let Some(t @ (Token::Star | Token::Slash)) = self.peek() {
            self.pos += 1;
            let right = self.factor();
            left = Node::Binary(if t == Token::Star { '*' } else { '/' }, Box::new(left), Box::new(right));
        }
        left
    }

    fn factor(&mut self) -> Node {
        let t = self.peek();
        self.pos += 1;
        match t {
            Some(Token::Number(n)) => Node::Number(n),
            Some(Token::Minus) => Node::Negate(Box::new(self.factor())),
            Some(Token::LParen) => {
                let inner = self.expression();
                self.pos += 1;
                inner
            }
            _ => Node::Number(0),
        }
    }
}

fn evaluate(node: &Node) -> i64 {
    match node {
        Node::Number(n) => *n,
        Node::Negate(inner) => -evaluate(inner),
        Node::Binary(op, l, r) => {
            let a = evaluate(l);
            let b = evaluate(r);
            match op {
                '+' => a.wrapping_add(b),
                '-' => a.wrapping_sub(b),
                '*' => a.wrapping_mul(b),
                _ => if b == 0 { 0 } else { a / b },
            }
        }
    }
}

struct Rng(i64);

impl Rng {
    fn next(&mut self) -> usize {
        self.0 = (self.0.wrapping_mul(1103515245).wrapping_add(12345)) & 0x7fffffff;
        (self.0 >> 8) as usize
    }
}

fn generate(rng: &mut Rng, depth: u32) -> String {
    if depth == 0 || rng.next() % 4 == 0 {
        return (rng.next() % 1000).to_string();
    }
    let op = ["+", "-", "*", "/"][rng.next() % 4];
    let left = generate(rng, depth - 1);
    let right = generate(rng, depth - 1);
    if rng.next() % 3 == 0 { format!("({left} {op} -{right})") } else { format!("({left} {op} {right})") }
}

fn main() {
    let mut rng = Rng(11);
    let expressions: Vec<String> = (0..2000).map(|_| generate(&mut rng, 10)).collect();
    let mut total: i64 = 0;
    let mut nodes = 0;
    for _ in 0..5 {
        for text in &expressions {
            let tokens = tokenize(text);
            nodes += tokens.len();
            let mut parser = Parser { tokens, pos: 0 };
            let tree = parser.expression();
            total = total.wrapping_add(evaluate(&tree));
        }
    }
    println!("tokens: {nodes}, total: {total}");
}
