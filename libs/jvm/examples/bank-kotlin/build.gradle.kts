// The bank example in Kotlin: three implementations of examples/bank.qed,
// checked with generated tests and with trace checking.
plugins {
    kotlin("jvm") version "2.3.21"
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

tasks.withType<JavaCompile> {
    options.release.set(17)
    options.encoding = "UTF-8" // Java 17 takes that of the system.
}

dependencies {
    implementation(project(":qedo-trace"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
    useJUnitPlatform()
    // The `qedo` command; the tests are skipped without it.
    environment("QEDO", System.getenv("QEDO") ?: "")
}

// Export the real compilation inputs for Qedo's out-of-process resolvers.
tasks.register("qedoClasspaths") {
    dependsOn("classes")
    doLast {
        for (name in listOf("main", "test")) {
            val out = layout.buildDirectory.file("qedo/$name.classpath").get().asFile
            out.parentFile.mkdirs()
            out.writeText(sourceSets[name].compileClasspath.asPath)
        }
    }
}
