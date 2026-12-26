package com.example;

import java.util.List;
import java.util.*;

public class Person {
    private String name;
    protected int age;
    public static final String KIND = "PERSON";

    public Person(String name, int age) {
        this.name = name;
        this.age = age;
    }

    public String getName() {
        return name;
    }

    protected void setAge(int value) {
        this.age = value;
    }

    private boolean isAdult() {
        return age >= 18;
    }
}
