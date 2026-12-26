plugins {
    kotlin("jvm") version "2.3.21"
}

repositories { mavenCentral() }

dependencies {
    testImplementation("io.zonky.test:embedded-postgres:2.2.3")
    // PostgreSQL 18, also for computers with an ARM processor.
    testRuntimeOnly(platform("io.zonky.test.postgres:embedded-postgres-binaries-bom:18.3.0"))
    testRuntimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-linux-arm64v8")
    testRuntimeOnly("io.zonky.test.postgres:embedded-postgres-binaries-darwin-arm64v8")
    testImplementation("com.zaxxer:HikariCP:6.3.0")
    testImplementation(platform("org.junit:junit-bom:5.11.3"))
    testImplementation("org.junit.jupiter:junit-jupiter")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
    useJUnitPlatform()
    // Show what went wrong, not only in which test.
    testLogging { exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL }
}
