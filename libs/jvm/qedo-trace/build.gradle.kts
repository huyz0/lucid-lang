plugins {
    `java-library`
    jacoco
    id("info.solidsoft.pitest") version "1.19.0"
}

java { withSourcesJar() }

tasks.withType<JavaCompile> {
    options.release.set(17)
    options.encoding = "UTF-8" // Java 17 takes that of the system.
}

dependencies {
    // Optional: the SLF4J sink and the JUnit helper need these only if used.
    compileOnly("org.slf4j:slf4j-api:2.0.16")
    compileOnly("org.junit.jupiter:junit-jupiter-api:5.11.3")

    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
    testImplementation("org.slf4j:slf4j-api:2.0.16")
    testImplementation("ch.qos.logback:logback-classic:1.5.12")
}

tasks.test {
    useJUnitPlatform()
    finalizedBy(tasks.jacocoTestReport)
}

tasks.jacocoTestReport {
    reports { xml.required.set(true) }
}

// At least 95% of lines covered.
tasks.jacocoTestCoverageVerification {
    violationRules {
        rule { limit { counter = "LINE"; minimum = "0.95".toBigDecimal() } }
    }
}

tasks.check { dependsOn(tasks.jacocoTestCoverageVerification) }

// Mutation testing: `gradle :qedo-trace:pitest`.
pitest {
    junit5PluginVersion.set("1.2.3")
    pitestVersion.set("1.31.1")
    targetClasses.set(listOf("io.github.huyz0.qedo.*"))
    threads.set(2)
    mutationThreshold.set(95)
    outputFormats.set(listOf("HTML", "XML"))
    timestampedReports.set(false)
}
