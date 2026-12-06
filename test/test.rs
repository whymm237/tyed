// Rust 语法测试文件
use std::collections::HashMap;

struct User {
    name: String,
    age: u32,
}

impl User {
    fn new(name: &str, age: u32) -> Self {
        let mut map: HashMap<String, u32> = HashMap::new();
        map.insert("key".to_string(), 100);
        
        let pi = 3.14159;
        let result = true;
        println!("User: {}, Age: {}", name, age);
        println!("Pi is roughly {}", pi);
        
        User {
            name: name.to_string(),
            age,
        }
    }
}

fn main() {
    let mut user = User::new("Alice", 30);
    user.age += 1;
    println!("Updated age: {}", user.age);
}
