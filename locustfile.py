from locust import HttpUser, task, between

class AuthzCacheUser(HttpUser):
    """
    Simulates users making compute-pairs requests
    Tests cache effectiveness by repeatedly hitting same endpoint
    """
    wait_time = between(0.1, 0.5)  # Random delay between requests

    @task
    def compute_pairs(self):
        """Make compute-pairs request"""
        self.client.post("/compute-pairs",
            json={
                "tenant_id": "123",
                "subject_srn": "user:u_742",
                "resource_srn": "grid:r_9001"
            },
            name="/compute-pairs"
        )
