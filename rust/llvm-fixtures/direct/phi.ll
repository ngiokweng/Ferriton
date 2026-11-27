define i8 @f(i8 %x) {
entry:
 %v = phi i8 [ %x, %entry ]
 ret i8 %v
}
