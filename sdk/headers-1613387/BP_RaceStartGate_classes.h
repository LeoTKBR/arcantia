// BlueprintGeneratedClass BP_RaceStartGate.BP_RaceStartGate_C
// Size: 0x678 (Inherited: 0x628)
struct ABP_RaceStartGate_C : ARace {
	struct FPointerToUberGraphFrame UberGraphFrame; // 0x628(0x08)
	struct UStaticMeshComponent* SM_BroomRace_FlagA1; // 0x630(0x08)
	struct UStaticMeshComponent* SM_BroomRace_FlagA; // 0x638(0x08)
	struct UStaticMeshComponent* SM_BroomRace_TopFlagA; // 0x640(0x08)
	struct UStaticMeshComponent* SM_BroomRace_TopFlagB; // 0x648(0x08)
	struct UStaticMeshComponent* SM_BRR_Post01; // 0x650(0x08)
	struct UStaticMeshComponent* SM_BRR_Post02; // 0x658(0x08)
	struct UStaticMeshComponent* SM_BRR_Post01_Base; // 0x660(0x08)
	struct UStaticMeshComponent* SM_BRR_Post01_Base1; // 0x668(0x08)
	struct UStaticMeshComponent* SM_BRR_RaceFlags; // 0x670(0x08)

	void OnRaceFinish(); // Function BP_RaceStartGate.BP_RaceStartGate_C.OnRaceFinish // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void OnRaceStart(); // Function BP_RaceStartGate.BP_RaceStartGate_C.OnRaceStart // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void OnRaceAbandoned(); // Function BP_RaceStartGate.BP_RaceStartGate_C.OnRaceAbandoned // (Event|Protected|BlueprintEvent) // @ game+0x3c2e300
	void ExecuteUbergraph_BP_RaceStartGate(int32_t EntryPoint); // Function BP_RaceStartGate.BP_RaceStartGate_C.ExecuteUbergraph_BP_RaceStartGate // (Final|UbergraphFunction) // @ game+0x3c2e300
};

