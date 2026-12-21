// The bank example in Kotlin: three implementations of examples/bank.lucid,
// checked with generated tests and with trace checking.
plugins {
    kotlin("jvm") version "2.0.21"
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }

tasks.withType<JavaCompile> { options.release.set(17) }

dependencies {
    implementation(project(":lucid-trace"))
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
    useJUnitPlatform()
    // The `lucid` command; the tests are skipped without it.
    environment("LUCID", System.getenv("LUCID") ?: "")
}

// Export the real compilation inputs for Lucid's out-of-process resolvers.
tasks.register("lucidClasspaths") {
    dependsOn("classes")
    doLast {
        for (name in listOf("main", "test")) {
            val out = layout.buildDirectory.file("lucid/$name.classpath").get().asFile
            out.parentFile.mkdirs()
            out.writeText(sourceSets[name].compileClasspath.asPath)
        }
    }
}
