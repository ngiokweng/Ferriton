define i8 @f(ptr %p) {
entry:
 %v = load i8, ptr %p
 ret i8 %v
}
