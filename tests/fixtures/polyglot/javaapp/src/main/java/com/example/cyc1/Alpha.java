package com.example.cyc1;

import com.example.cyc2.Beta;

public class Alpha {
    public static int cycle(int v) {
        return Beta.back(v) + 1;
    }

    public static int fromAlpha(int v) {
        return v * 3;
    }
}