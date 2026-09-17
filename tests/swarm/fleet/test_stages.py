"""Wake decisions follow current explicit stage dependencies and partner consent."""

import unittest
from engram_swarm.agents.fleet import _worker_actionable


class StageWakeTests(unittest.TestCase):
    def test_waits_for_dependency_then_partner_consent_then_primary_effect(self):
        first = {"definition": {"stageName": "pickup"}, "status": "RUNNING", "primaryRobotId": "a"}
        second = {
            "definition": {"stageName": "carry", "requiredPredecessors": ["pickup"]},
            "status": "READY",
            "primaryRobotId": "a",
            "partnerRobotId": "l",
            "partnerConsentCurrent": False,
        }
        task = {"state": "TASK_STATE_RUNNING", "assignedRobotId": "a", "stages": [first, second]}
        self.assertFalse(_worker_actionable(task, "a"))
        self.assertFalse(_worker_actionable(task, "l"))
        first["status"] = "VERIFIED"
        self.assertFalse(_worker_actionable(task, "a"))
        self.assertTrue(_worker_actionable(task, "l"))
        self.assertFalse(_worker_actionable(task, "outsider"))
        second["partnerConsentCurrent"] = True
        self.assertTrue(_worker_actionable(task, "a"))
        self.assertFalse(_worker_actionable(task, "l"))
        second["status"] = "RUNNING"
        self.assertFalse(_worker_actionable(task, "a"))
        second["status"] = "UNKNOWN"
        self.assertTrue(_worker_actionable(task, "a"))
        self.assertTrue(_worker_actionable(task, "l"))
