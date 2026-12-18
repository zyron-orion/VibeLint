package com.example.dup;

public class DupTwo {
    public static int legacyTotal(int amount, int percent) {
        int charge = amount * percent / 100;
        int base = amount + charge;
        int result = (base * 100 + 50) / 100;
        if (result < 0) {
            return 0;
        }
        return result;
    }
}