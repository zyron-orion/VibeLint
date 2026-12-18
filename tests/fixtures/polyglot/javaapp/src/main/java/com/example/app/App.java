package com.example.app;

import com.example.cyc1.Alpha;
import com.example.dup.DupOne;
import com.example.dup.DupTwo;
import com.example.util.Strings;

public class App {
    public static void main(String[] args) {
        System.out.println(Strings.upper("hi"));
        System.out.println(Alpha.cycle(3));
        System.out.println(DupOne.legacyTotal(10, 2));
        System.out.println(DupTwo.legacyTotal(10, 2));
        System.out.println(new App().helper(3));
    }

    private int helper(int x) {
        if (x > 0 && x < 10) {
            return x * 2;
        }
        return 0;
    }

    private int spare(int x) {
        return x + 1;
    }
}