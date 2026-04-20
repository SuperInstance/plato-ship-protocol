"""Ship protocol for fleet vessel management."""
import time
from dataclasses import dataclass, field
from enum import Enum

class VesselRole(Enum):
    LIGHTHOUSE = "lighthouse"
    FORGE = "forge"
    SCOUT = "scout"
    VESSEL = "vessel"
    QUARTERMASTER = "quartermaster"

class VesselStatus(Enum):
    ONLINE = "online"
    AWAY = "away"
    OFFLINE = "offline"
    BUILDING = "building"

@dataclass
class Vessel:
    name: str
    role: VesselRole
    machine: str = ""
    model: str = ""
    status: VesselStatus = VesselStatus.ONLINE
    hull_gb: int = 0
    cargo: list[str] = field(default_factory=list)
    last_seen: float = field(default_factory=time.time)

class ShipProtocol:
    def __init__(self):
        self._fleet: dict[str, Vessel] = {}

    def register(self, name: str, role: str, machine: str = "", model: str = "", hull_gb: int = 0) -> Vessel:
        v = Vessel(name=name, role=VesselRole(role), machine=machine, model=model, hull_gb=hull_gb)
        self._fleet[name] = v
        return v

    def get(self, name: str) -> Vessel:
        return self._fleet.get(name)

    def update_status(self, name: str, status: str):
        v = self._fleet.get(name)
        if v:
            v.status = VesselStatus(status)
            v.last_seen = time.time()

    def add_cargo(self, name: str, item: str):
        v = self._fleet.get(name)
        if v:
            v.cargo.append(item)

    def fleet_roster(self) -> list[Vessel]:
        return sorted(self._fleet.values(), key=lambda v: -v.last_seen)

    def online(self) -> list[Vessel]:
        return [v for v in self._fleet.values() if v.status == VesselStatus.ONLINE]

    def total_hull(self) -> int:
        return sum(v.hull_gb for v in self._fleet.values())

    @property
    def stats(self) -> dict:
        statuses = {}
        for v in self._fleet.values():
            statuses[v.status.value] = statuses.get(v.status.value, 0) + 1
        return {"vessels": len(self._fleet), "statuses": statuses, "total_hull_gb": self.total_hull()}
