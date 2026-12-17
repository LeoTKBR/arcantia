// Class AIPathScheduler.AIPath
// Size: 0x328 (Inherited: 0x248)
struct AAIPath : AActor {
	float BlendScale; // 0x248(0x04)
	bool UseAsEscapePath; // 0x24c(0x01)
	bool BranchOnly; // 0x24d(0x01)
	char pad_24E[0x2]; // 0x24e(0x02)
	struct TArray<struct FPathScheduleData> PathSchedule; // 0x250(0x10)
	bool bStartActive; // 0x260(0x01)
	bool bApparateOnDeactivate; // 0x261(0x01)
	bool bAllowGroups; // 0x262(0x01)
	char pad_263[0x1]; // 0x263(0x01)
	float MinStationHangTime; // 0x264(0x04)
	float MaxStationHangTime; // 0x268(0x04)
	char pad_26C[0x4]; // 0x26c(0x04)
	struct UPathComponent* PathComponent; // 0x270(0x08)
	struct TArray<struct FBranchTagCommand> BranchCommands; // 0x278(0x10)
	struct TArray<struct FStationTagCommand> StationCommands; // 0x288(0x10)
	bool bDataTransfered; // 0x298(0x01)
	char pad_299[0x8f]; // 0x299(0x8f)

	void EnableApparate(bool InEnable); // Function AIPathScheduler.AIPath.EnableApparate // (Final|Native|Public|BlueprintCallable) // @ game+0x3899490
	void Deactivate(); // Function AIPathScheduler.AIPath.Deactivate // (Final|Native|Public|BlueprintCallable) // @ game+0x3899470
	void Activate(); // Function AIPathScheduler.AIPath.Activate // (Final|Native|Public|BlueprintCallable) // @ game+0x3899450
};

