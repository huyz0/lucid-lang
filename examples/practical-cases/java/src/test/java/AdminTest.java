import io.github.huyz0.qedo.Explore;
import io.github.huyz0.qedo.Tracer;
import java.util.Map;
import java.util.Set;
import java.util.TreeSet;
import org.junit.jupiter.api.Test;

class AdminTest {
  static class Team {
    final Set<Integer> admins = new TreeSet<>(Set.of(1, 2));
    final Tracer diary;

    Team(Tracer diary) {
      this.diary = diary;
    }

    /** Lets an admin leave, but never the last one. */
    boolean leave(int admin) {
      diary.checkpoint(admin); // The other one may come in here.
      synchronized (this) {
        boolean enough = admins.size() > 1;
        if (!enough) return false;
        admins.remove(admin);
        diary.step("leave").actor("Admin", admin).set("admins", admins).emit();
        return true;
      }
    }
  }

  @Test
  void lastAdmin() {
    Explore.explore("last-admin.qed", diary -> {
      var team = new Team(diary);
      return new Explore.Calls(() -> Map.of("admins", team.admins))
          .call("Admin 1", () -> team.leave(1))
          .call("Admin 2", () -> team.leave(2));
    });
  }
}
