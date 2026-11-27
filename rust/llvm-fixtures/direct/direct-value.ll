define i8 @f(i8 %x, i8 %y) {
entry:
 %a = sub i8 %x, %y
 %v = add i8 %a, 1
 ret i8 %v
}
