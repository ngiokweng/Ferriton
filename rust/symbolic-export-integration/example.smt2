(define-fun bswap8 ((value (_ BitVec 8))) (_ BitVec 8)
    value
)

(define-fun bswap16 ((value (_ BitVec 16))) (_ BitVec 16)
  (bvor
    (bvshl
      (bvand value (_ bv255 16))
      (_ bv8 16)
    )
    (bvand (bvlshr value (_ bv8 16)) (_ bv255 16))
  )
)

(define-fun bswap32 ((value (_ BitVec 32))) (_ BitVec 32)
  (bvor
    (bvshl
      (bvor
        (bvshl
          (bvor
            (bvshl
              (bvand value (_ bv255 32))
              (_ bv8 32)
            )
            (bvand (bvlshr value (_ bv8 32)) (_ bv255 32))
          )
          (_ bv8 32)
        )
        (bvand (bvlshr value (_ bv16 32)) (_ bv255 32))
      )
      (_ bv8 32)
    )
    (bvand (bvlshr value (_ bv24 32)) (_ bv255 32))
  )
)

(define-fun bswap64 ((value (_ BitVec 64))) (_ BitVec 64)
  (bvor
    (bvshl
      (bvor
        (bvshl
          (bvor
            (bvshl
              (bvor
                (bvshl
                  (bvor
                    (bvshl
                      (bvor
                        (bvshl
                          (bvor
                            (bvshl
                              (bvand value (_ bv255 64))
                              (_ bv8 64)
                            )
                            (bvand (bvlshr value (_ bv8 64)) (_ bv255 64))
                          )
                          (_ bv8 64)
                        )
                        (bvand (bvlshr value (_ bv16 64)) (_ bv255 64))
                      )
                      (_ bv8 64)
                    )
                    (bvand (bvlshr value (_ bv24 64)) (_ bv255 64))
                  )
                  (_ bv8 64)
                )
                (bvand (bvlshr value (_ bv32 64)) (_ bv255 64))
              )
              (_ bv8 64)
            )
            (bvand (bvlshr value (_ bv40 64)) (_ bv255 64))
          )
          (_ bv8 64)
        )
        (bvand (bvlshr value (_ bv48 64)) (_ bv255 64))
      )
      (_ bv8 64)
    )
    (bvand (bvlshr value (_ bv56 64)) (_ bv255 64))
  )
)

(declare-fun input_value () (_ BitVec 64))
(define-fun ref!0 () (_ BitVec 64) input_value)
(define-fun ref!1 () (_ BitVec 64) (bvadd ref!0 (_ bv1 64))) ; ADD(S) operation - 0x4000: add x0, x1, #1
(define-fun ref!3 () (_ BitVec 64) (bvxor ref!1 ref!0)) ; EOR operation - 0x4004: eor x0, x0, x1
