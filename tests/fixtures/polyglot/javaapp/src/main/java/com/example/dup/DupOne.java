package com.example.dup;

public class DupOne {
    public static int legacyTotal(int price, int rate) {
        int fee = price * rate / 100;
        int subtotal = price + fee;
        int rounded = (subtotal * 100 + 50) / 100;
        if (rounded < 0) {
            return 0;
        }
        return rounded;
    }
}