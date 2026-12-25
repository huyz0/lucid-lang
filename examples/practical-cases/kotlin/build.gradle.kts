plugins {
    kotlin("jvm") version "2.3.21"
}

repositories { mavenCentral() }

dependencies {
    testImplementation("io.github.huyz0.qedo:qedo-trace")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
    useJUnitPlatform()
    // Run the tests again when a model changes.
    inputs.files(fileTree(projectDir) { include("*.qed") })
    // Show which step went wrong, not only which test.
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
}
