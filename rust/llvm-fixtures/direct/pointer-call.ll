declare ptr @other()
define ptr @f() { %v = call ptr @other()
ret ptr %v }