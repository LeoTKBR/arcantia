// Class Mastermind.MastermindActorComponent
// Size: 0xd8 (Inherited: 0xd0)
struct UMastermindActorComponent : UActorComponent {
	char pad_D0[0x8]; // 0xd0(0x08)

	struct FMastermindCommandResult TeleportPlayerPawn(float InX, float InY, float InZ); // Function Mastermind.MastermindActorComponent.TeleportPlayerPawn // (Native|Event|Protected|BlueprintCallable|BlueprintEvent) // @ game+0x2820970
	void ServerTeleport(float InX, float InY, float InZ); // Function Mastermind.MastermindActorComponent.ServerTeleport // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x281fa30
	void ServerLookInDirection(float InPitch, float InYaw, float InRoll); // Function Mastermind.MastermindActorComponent.ServerLookInDirection // (Net|NetReliable|Native|Event|Protected|NetServer|NetValidate) // @ game+0x281f8e0
	void SendMastermindMessage(struct FMastermindCommandResult& InMastermindMessage); // Function Mastermind.MastermindActorComponent.SendMastermindMessage // (Final|Native|Static|Protected|HasOutParms|BlueprintCallable) // @ game+0x281f760
	void QATeleport(float InX, float InY, float InZ); // Function Mastermind.MastermindActorComponent.QATeleport // (Final|Exec|Native|Public) // @ game+0x281f640
	void QALookInDirection(float InPitch, float InYaw, float InRoll); // Function Mastermind.MastermindActorComponent.QALookInDirection // (Exec|Native|Public) // @ game+0x281f480
	struct FMastermindCommandResult NativeTeleportPlayerPawn(float InX, float InY, float InZ); // Function Mastermind.MastermindActorComponent.NativeTeleportPlayerPawn // (Native|Protected) // @ game+0x281eb30
	struct FMastermindCommandResult NativeLookInDirection(float InPitch, float InYaw, float InRoll); // Function Mastermind.MastermindActorComponent.NativeLookInDirection // (Native|Protected) // @ game+0x281e990
	struct FMastermindCommandResult LookInDirection(float InPitch, float InYaw, float InRoll); // Function Mastermind.MastermindActorComponent.LookInDirection // (Native|Event|Protected|BlueprintCallable|BlueprintEvent) // @ game+0x281df20
	struct APlayerController* GetOwniningPlayerController(); // Function Mastermind.MastermindActorComponent.GetOwniningPlayerController // (Final|Native|Protected|BlueprintCallable|BlueprintPure|Const) // @ game+0x281d820
	void ClientSendMastermindMessage(struct FMastermindCommandResult InMastermindMessage); // Function Mastermind.MastermindActorComponent.ClientSendMastermindMessage // (Net|NetReliable|Native|Event|Protected|NetClient|NetValidate) // @ game+0x281c570
};

// Class Mastermind.MastermindBPLibrary
// Size: 0x28 (Inherited: 0x28)
struct UMastermindBPLibrary : UBlueprintFunctionLibrary {

	void SimulateTappedInput(struct UObject* InWorldContextObject, struct FKey InInputKey); // Function Mastermind.MastermindBPLibrary.SimulateTappedInput // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x2820840
	void SimulateInput(struct UObject* InWorldContextObject, struct FKey InInputKey, enum class EInputEvent InInputEvent); // Function Mastermind.MastermindBPLibrary.SimulateInput // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x28206d0
	void SimulateAxis(struct UObject* InWorldContextObject, struct FKey InInputKey, float InDelta); // Function Mastermind.MastermindBPLibrary.SimulateAxis // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x2820560
	void MastermindSendTestResults(struct UObject* InWorldContextObject, struct TArray<struct FMastermindTestResult>& InTestResults); // Function Mastermind.MastermindBPLibrary.MastermindSendTestResults // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281e860
	void MastermindSendTestResultMessage(struct UObject* InWorldContextObject, struct FMastermindTestResultMessage& InResult); // Function Mastermind.MastermindBPLibrary.MastermindSendTestResultMessage // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281e750
	void MastermindSendTestResult(struct UObject* InWorldContextObject, struct FString InName, bool bInIsSuccess); // Function Mastermind.MastermindBPLibrary.MastermindSendTestResult // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x281e630
	void MastermindSendStepResult(struct UObject* InWorldContextObject, struct FString InMessage, bool bInIsSuccess, enum class ETestSuccess InTestSuccess, struct TArray<struct FString>& InArtifacts, struct UMastermindJsonObject* InData); // Function Mastermind.MastermindBPLibrary.MastermindSendStepResult // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281e400
	void MastermindSendProgressUpdateMessage(struct UObject* InWorldContextObject, struct FMastermindProgressUpdate& InUpdate); // Function Mastermind.MastermindBPLibrary.MastermindSendProgressUpdateMessage // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281e2d0
	void MastermindSendProgressUpdate(struct UObject* InWorldContextObject, struct FString InMessage); // Function Mastermind.MastermindBPLibrary.MastermindSendProgressUpdate // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x281e200
	void MastermindSendCommandResultMessage(struct UObject* InWorldContextObject, struct FMastermindCommandResult& InResult); // Function Mastermind.MastermindBPLibrary.MastermindSendCommandResultMessage // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281e0c0
	struct FMastermindTestResult CreateMastermindTestResult(struct UObject* InWorldContextObject, struct FString InName, bool bInIsSuccess); // Function Mastermind.MastermindBPLibrary.CreateMastermindTestResult // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x281ca20
	struct FMastermindProgressUpdate CreateMastermindProgressUpdate(struct UObject* InWorldContextObject, struct FString InMessage); // Function Mastermind.MastermindBPLibrary.CreateMastermindProgressUpdate // (Final|Native|Static|Public|BlueprintCallable) // @ game+0x281c920
	struct FMastermindCommandResult CreateMastermindCommandResult(struct UObject* InWorldContextObject, struct FString InMessage, bool bInIsSuccess, enum class ETestSuccess InTestSuccess, struct TArray<struct FString>& InArtifacts, struct UMastermindJsonObject* InData); // Function Mastermind.MastermindBPLibrary.CreateMastermindCommandResult // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281c690
};

// Class Mastermind.MastermindDebugCommandManager
// Size: 0x60 (Inherited: 0x28)
struct UMastermindDebugCommandManager : UObject {
	char pad_28[0x38]; // 0x28(0x38)

	void SetSessionId(struct FString InSessionId); // Function Mastermind.MastermindDebugCommandManager.SetSessionId // (Native|Public|BlueprintCallable) // @ game+0x2820290
	void SetBuild(struct FString InBuild); // Function Mastermind.MastermindDebugCommandManager.SetBuild // (Native|Public|BlueprintCallable) // @ game+0x281fd70
	void SendMastermindMessage(struct FMastermindMessage& InMastermindMessage); // Function Mastermind.MastermindDebugCommandManager.SendMastermindMessage // (Final|Native|Static|Protected|HasOutParms|BlueprintCallable) // @ game+0x281f850
	void QATakeScreenshot(struct FString InFilename); // Function Mastermind.MastermindDebugCommandManager.QATakeScreenshot // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f5a0
	void QAHangGame(); // Function Mastermind.MastermindDebugCommandManager.QAHangGame // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f460
	void QAGameIsReady(); // Function Mastermind.MastermindDebugCommandManager.QAGameIsReady // (Exec|Native|Public|BlueprintCallable) // @ game+0x24cd1d0
	void QADelayedConsoleCommand(struct FString InCommand, int32_t InDelayTime); // Function Mastermind.MastermindDebugCommandManager.QADelayedConsoleCommand // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f380
	void QACreateLargeLogResponse(); // Function Mastermind.MastermindDebugCommandManager.QACreateLargeLogResponse // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f360
	void QACreateArtifactFolder(struct FString InData, struct FString InFilename, int32_t InNumArtifacts); // Function Mastermind.MastermindDebugCommandManager.QACreateArtifactFolder // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f220
	void QACreateArtifact(struct FString InData, struct FString InFilename); // Function Mastermind.MastermindDebugCommandManager.QACreateArtifact // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f120
	void QACrashGame(); // Function Mastermind.MastermindDebugCommandManager.QACrashGame // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f100
	void QAConsoleCommand(struct FString InCommand); // Function Mastermind.MastermindDebugCommandManager.QAConsoleCommand // (Exec|Native|Public|BlueprintCallable) // @ game+0x281f060
	void QAAssertVerify(bool bInIsSuccess); // Function Mastermind.MastermindDebugCommandManager.QAAssertVerify // (Exec|Native|Public|BlueprintCallable) // @ game+0x281efd0
	void QAAssertEnsure(bool bInIsSuccess); // Function Mastermind.MastermindDebugCommandManager.QAAssertEnsure // (Exec|Native|Public|BlueprintCallable) // @ game+0x281ef40
	void QAAssertCheck(bool bInIsSuccess); // Function Mastermind.MastermindDebugCommandManager.QAAssertCheck // (Exec|Native|Public|BlueprintCallable) // @ game+0x281eeb0
	void QAAppendToFile(struct FString inString, struct FString InFilename); // Function Mastermind.MastermindDebugCommandManager.QAAppendToFile // (Native|Public|BlueprintCallable) // @ game+0x281edb0
	void PMMC(int32_t InPlayerIndex, struct FString InCommand); // Function Mastermind.MastermindDebugCommandManager.PMMC // (Exec|Native|Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x281ecd0
	bool NativeIsGameReady(); // Function Mastermind.MastermindDebugCommandManager.NativeIsGameReady // (Native|Public|Const) // @ game+0x281e960
	void MMC(struct FString InCommand); // Function Mastermind.MastermindDebugCommandManager.MMC // (Exec|Native|Event|Public|BlueprintCallable|BlueprintEvent) // @ game+0x24d5d50
	bool IsGameReady(); // Function Mastermind.MastermindDebugCommandManager.IsGameReady // (Native|Event|Public|BlueprintCallable|BlueprintEvent|BlueprintPure|Const) // @ game+0x1347790
	void DoMMC(struct FString InCommand, int32_t InPlayerIndex); // Function Mastermind.MastermindDebugCommandManager.DoMMC // (Final|Native|Public) // @ game+0x281cb80
};

// Class Mastermind.MastermindFileHelper
// Size: 0x28 (Inherited: 0x28)
struct UMastermindFileHelper : UBlueprintFunctionLibrary {

	bool GetVideoCaptureArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetVideoCaptureArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281de20
	bool GetScreenshotArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetScreenshotArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281da50
	bool GetProjectLogArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetProjectLogArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281d950
	bool GetProfilingArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetProfilingArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281d850
	bool GetBugItArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetBugItArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281d2a0
	bool GetAutomationTransientArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetAutomationTransientArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281cf60
	bool GetAutomationLogArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetAutomationLogArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281ce60
	bool GetAutomationArtifactPath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetAutomationArtifactPath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281cd60
	bool GetArtifactAbsolutePath(struct FString InPath, struct FString& OutPath); // Function Mastermind.MastermindFileHelper.GetArtifactAbsolutePath // (Final|Native|Static|Public|HasOutParms|BlueprintCallable) // @ game+0x281cc60
};

// Class Mastermind.MastermindJsonObject
// Size: 0x78 (Inherited: 0x28)
struct UMastermindJsonObject : UObject {
	char pad_28[0x50]; // 0x28(0x50)

	struct FString ToJsonString(); // Function Mastermind.MastermindJsonObject.ToJsonString // (Native|Public|BlueprintCallable) // @ game+0x2820b10
	void SetStringListField(struct FString InKey, struct TArray<struct FString>& InValues); // Function Mastermind.MastermindJsonObject.SetStringListField // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2820430
	void SetStringField(struct FString InKey, struct FString InValue); // Function Mastermind.MastermindJsonObject.SetStringField // (Native|Public|BlueprintCallable) // @ game+0x2820330
	void SetObjectListField(struct FString InKey, struct TArray<struct UMastermindJsonObject*>& InValues); // Function Mastermind.MastermindJsonObject.SetObjectListField // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x2820190
	void SetObjectField(struct FString InKey, struct UMastermindJsonObject* InValue); // Function Mastermind.MastermindJsonObject.SetObjectField // (Native|Public|BlueprintCallable) // @ game+0x28200a0
	void SetNumberListField(struct FString InKey, struct TArray<float>& InValues); // Function Mastermind.MastermindJsonObject.SetNumberListField // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281ffa0
	void SetNumberField(struct FString InKey, float InValue); // Function Mastermind.MastermindJsonObject.SetNumberField // (Native|Public|BlueprintCallable) // @ game+0x281feb0
	void SetNullField(struct FString InKey); // Function Mastermind.MastermindJsonObject.SetNullField // (Native|Public|BlueprintCallable) // @ game+0x281fe10
	void SetBooleanListField(struct FString InKey, struct TArray<bool>& InValues); // Function Mastermind.MastermindJsonObject.SetBooleanListField // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281fc70
	void SetBooleanField(struct FString InKey, bool InValue); // Function Mastermind.MastermindJsonObject.SetBooleanField // (Native|Public|BlueprintCallable) // @ game+0x281fb80
	bool HasAnyFields(); // Function Mastermind.MastermindJsonObject.HasAnyFields // (Native|Public|BlueprintCallable|BlueprintPure|Const) // @ game+0x17a2bd0
	struct TArray<struct FString> GetStringListFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetStringListFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281dc90
	struct FString GetStringFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetStringFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281db50
	struct TArray<struct UMastermindJsonObject*> GetObjectListFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetObjectListFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d6e0
	struct UMastermindJsonObject* GetObjectFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetObjectFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d5e0
	struct TArray<float> GetNumberListFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetNumberListFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d4a0
	float GetNumberFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetNumberFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d3a0
	struct TArray<bool> GetBooleanListFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetBooleanListFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d160
	bool GetBooleanFieldOrDefault(struct FString InKey, bool& bOutHasField); // Function Mastermind.MastermindJsonObject.GetBooleanFieldOrDefault // (Native|Public|HasOutParms|BlueprintCallable) // @ game+0x281d060
};

// Class Mastermind.MastermindSettings
// Size: 0xa8 (Inherited: 0x38)
struct UMastermindSettings : UDeveloperSettings {
	struct TSoftClassPtr<UMastermindDebugCommandManager> MastermindDebugCommandManagerClass; // 0x38(0x28)
	float MastermindTickInterval; // 0x60(0x04)
	char pad_64[0x4]; // 0x64(0x04)
	struct TSoftClassPtr<UMastermindActorComponent> MastermindActorComponentClass; // 0x68(0x28)
	bool bIsActivatedByDefault; // 0x90(0x01)
	char pad_91[0x3]; // 0x91(0x03)
	int32_t MastermindTCPPort; // 0x94(0x04)
	int32_t MaxClientConnections; // 0x98(0x04)
	char pad_9C[0xc]; // 0x9c(0x0c)
};

