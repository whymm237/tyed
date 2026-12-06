# Python 语法测试文件
import os
from typing import List

@app.route("/")
def hello_world(name: str, age: int) -> None:
    print(f"Hello, {name}! You are {age} years old.")
    
    x = 3.14159
    is_valid = True
    nothing = None
    
    if is_valid and age > 18:
        print("Adult")
    else:
        print("Minor")
        
    items = [1, 2, 3]
    for item in items:
        print(f"Item: {item}")

class MyClass:
    def __init__(self):
        self.name = "Python"