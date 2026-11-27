declare i8 @other(i8)
define i8 @f(i8 %x, i8 %y) {
entry:
 %v = call i8 @other(i8 %x)
 ret i8 %v
}
